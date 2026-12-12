use app::models::User;
use app::modules::admin::permissions::seed_permissions_and_default_roles;
use app::modules::admin::wallet_ops;
use app::modules::identity::actions::RequestContext;
use app::modules::ledger::engine::get_user_main_wallet;
use app::modules::ledger::reconciliation;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_view_deposit_instructions_and_submit_receipts_for_admin_approval(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("receipts")?;
    seed_permissions_and_default_roles().await?;

    let alice = create!(User::factory() {
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let bob = User::factory().create().await?;
    let super_admin = User::factory().super_admin().create().await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": alice.email, "password": "Password123!" }))
        .await;
    let alice_token = login.json()["token"].as_str().unwrap().to_owned();

    // Bank transfer instructions are visible to verified users
    let instructions = app.get("/api/v1/wallet/deposit-instructions").token(&alice_token).await;
    instructions.assert_ok();
    assert!(
        !instructions.json()["deposit_bank_accounts"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Submit deposit with multipart receipt upload
    let submit = app
        .post("/api/v1/wallet/deposits")
        .token(&alice_token)
        .attach("receipt", Attachment::fake_image("receipt.png", 320, 240))
        .form([
            ("amount_minor", "25000"),
            ("sender_bank_name", "Horizon National Bank"),
            ("sender_account_name", "Alice Smith"),
            ("transfer_reference", "TRX-DEP-001"),
        ])
        .await;
    submit.assert_created();
    let deposit_id = submit.json()["deposit"]["id"].as_i64().unwrap();
    let receipt_path = submit.json()["deposit"]["receipt_path"].as_str().unwrap().to_owned();
    assert_eq!(submit.json()["deposit"]["status"], "pending");

    disk.assert_exists(&receipt_path).await;

    // Owner and finance/super admin can download receipt; another user gets 403
    app.get(format!("/api/v1/wallet/deposits/{deposit_id}/receipt"))
        .token(&alice_token)
        .await
        .assert_ok();

    app.get(format!("/api/v1/wallet/deposits/{deposit_id}/receipt"))
        .acting_as(&bob)
        .await
        .assert_forbidden();

    app.get(format!("/api/v1/admin/deposits/{deposit_id}/receipt"))
        .acting_as(&super_admin)
        .await
        .assert_ok();

    // Pending deposit blocks account deactivation
    app.post("/api/v1/me/deactivate")
        .token(&alice_token)
        .json(json!({ "password": "Password123!" }))
        .await
        .assert_status(422)
        .assert_json_path("error", "deactivation_blocked");

    // Admin approves deposit -> wallet credited + reconciled
    app.post(format!("/api/v1/admin/deposits/{deposit_id}/approve"))
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_json_path("deposit.status", "approved");

    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 25_000);
    assert!(reconciliation::reconcile_all().await?.is_healthy);

    // Double approval is rejected (409)
    app.post(format!("/api/v1/admin/deposits/{deposit_id}/approve"))
        .acting_as(&super_admin)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn rejected_deposit_does_not_credit_wallet_and_frozen_users_cannot_submit(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("receipts")?;
    seed_permissions_and_default_roles().await?;

    let alice = create!(User::factory() { default_currency: "USD" }).await?;
    let super_admin = User::factory().super_admin().create().await?;

    let submit = app
        .post("/api/v1/wallet/deposits")
        .acting_as(&alice)
        .attach("receipt", Attachment::fake_image("receipt2.png", 320, 240))
        .form([
            ("amount_minor", "10000"),
            ("sender_bank_name", "Horizon National Bank"),
            ("sender_account_name", "Alice"),
            ("transfer_reference", "TRX-DEP-002"),
        ])
        .await;
    submit.assert_created();
    let deposit_id = submit.json()["deposit"]["id"].as_i64().unwrap();

    app.post(format!("/api/v1/admin/deposits/{deposit_id}/reject"))
        .acting_as(&super_admin)
        .json(json!({ "reason": "Receipt amount mismatch" }))
        .await
        .assert_ok()
        .assert_json_path("deposit.status", "rejected");

    let refreshed = User::find_or_fail(alice.id).await?;
    wallet_ops::freeze_user(
        &super_admin,
        refreshed,
        "Suspicious deposit pattern".to_owned(),
        RequestContext {
            ip_address: None,
            user_agent: None,
        },
    )
    .await?;

    let frozen_alice = User::find_or_fail(alice.id).await?;
    app.post("/api/v1/wallet/deposits")
        .acting_as(&frozen_alice)
        .attach("receipt", Attachment::fake_image("receipt3.png", 320, 240))
        .form([
            ("amount_minor", "10000"),
            ("sender_bank_name", "Horizon National Bank"),
            ("sender_account_name", "Alice"),
            ("transfer_reference", "TRX-DEP-003"),
        ])
        .await
        .assert_status(423)
        .assert_json_path("error", "account_frozen");

    Ok(())
}

#[laravel::test]
async fn users_can_submit_deposit_with_only_amount_and_receipt(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("receipts")?;
    let alice = create!(User::factory() {
        name: "Alice Minimal",
        default_currency: "EGP",
    })
    .await?;

    let submit = app
        .post("/api/v1/wallet/deposits")
        .acting_as(&alice)
        .attach("receipt", Attachment::fake_image("proof.png", 320, 240))
        .form([("amount_minor", "500000")])
        .await;

    submit.assert_created();
    submit.assert_json_path("deposit.status", "pending");
    submit.assert_json_path("deposit.sender_bank_name", "Bank Transfer");
    submit.assert_json_path("deposit.sender_account_name", "Alice Minimal");

    let transfer_ref = submit.json()["deposit"]["transfer_reference"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(transfer_ref.starts_with("DEP-"));

    let receipt_path = submit.json()["deposit"]["receipt_path"].as_str().unwrap().to_owned();
    disk.assert_exists(&receipt_path).await;

    Ok(())
}
