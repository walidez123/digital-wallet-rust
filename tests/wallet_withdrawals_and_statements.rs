use app::models::User;
use app::modules::admin::permissions::seed_permissions_and_default_roles;
use app::modules::ledger::engine::{
    self, PostTransactionRequest, PostingLeg, ensure_user_main_wallet, get_system_account, get_user_main_wallet,
    get_user_withdrawal_hold,
};
use app::modules::ledger::models::{AccountType, EntryDirection, LedgerTransactionKind};
use app::modules::ledger::reconciliation;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn seed_usd(user: &User, amount_minor: i64, key: &str) -> laravel::Result<()> {
    let wallet = ensure_user_main_wallet(user.id, "USD").await?;
    let clearing = get_system_account(AccountType::SystemDepositClearing, "USD").await?;
    engine::post_transaction(PostTransactionRequest {
        idempotency_key: key.to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: Some("Seed for withdrawal tests".to_owned()),
        metadata_json: None,
        created_by_user_id: Some(user.id),
        legs: vec![
            PostingLeg {
                account_id: clearing.id,
                direction: EntryDirection::Debit,
                amount_minor,
                currency: "USD".to_owned(),
            },
            PostingLeg {
                account_id: wallet.id,
                direction: EntryDirection::Credit,
                amount_minor,
                currency: "USD".to_owned(),
            },
        ],
    })
    .await?;
    Ok(())
}

async fn login_and_set_pin(app: &Application, user: &User, pin: &str) -> String {
    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": user.email, "password": "Password123!" }))
        .await;
    let token = login.json()["token"].as_str().unwrap().to_owned();
    app.put("/api/v1/me/pin")
        .token(&token)
        .json(json!({
            "current_password": "Password123!",
            "pin": pin,
        }))
        .await
        .assert_ok();
    token
}

#[laravel::test]
async fn withdrawal_two_phase_escrow_supports_cancel_reject_and_admin_settlement(
    app: Application,
) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let super_admin = User::factory().super_admin().create().await?;
    let alice = create!(User::factory() {
        username: "alice_wd",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;

    seed_usd(&alice, 50_000, "wd-seed-1").await?;
    let token = login_and_set_pin(&app, &alice, "2468").await;

    // Save a bank account
    let bank_res = app
        .post("/api/v1/wallet/bank-accounts")
        .token(&token)
        .json(json!({
            "bank_name": "Horizon National Bank",
            "account_holder_name": "Alice Smith",
            "account_number": "99887766",
            "iban": "US00HORZ99887766",
            "currency": "USD",
            "is_default": true
        }))
        .await;
    bank_res.assert_created();
    let bank_id = bank_res.json()["bank_account"]["id"].as_i64().unwrap();

    // 1. Request withdrawal of $100.00 (10_000 minor); default fee = 100 fixed + 1% (100) = 200 -> hold = 10_200
    let req1 = app
        .post("/api/v1/wallet/withdrawals")
        .token(&token)
        .header("idempotency-key", "wd-1")
        .json(json!({
            "amount_minor": 10_000,
            "bank_account_id": bank_id,
            "pin": "2468"
        }))
        .await;
    req1.assert_created();
    let wd1_id = req1.json()["withdrawal"]["id"].as_i64().unwrap();
    assert_eq!(req1.json()["withdrawal"]["fee_minor"], 200);
    assert_eq!(req1.json()["withdrawal"]["total_hold_minor"], 10_200);
    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 39_800);
    assert_eq!(get_user_withdrawal_hold(alice.id, "USD").await?.balance_minor, 10_200);

    // Pending withdrawal blocks deactivation even before funds settle
    app.post("/api/v1/me/deactivate")
        .token(&token)
        .json(json!({ "password": "Password123!", "pin": "2468" }))
        .await
        .assert_status(422)
        .assert_json_path("error", "deactivation_blocked");

    // User cancels wd1 -> hold released back to UserMain
    app.post(format!("/api/v1/wallet/withdrawals/{wd1_id}/cancel"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("withdrawal.status", "cancelled");

    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 50_000);
    assert_eq!(get_user_withdrawal_hold(alice.id, "USD").await?.balance_minor, 0);

    // 2. Second withdrawal -> admin rejects -> hold released back to UserMain
    let req2 = app
        .post("/api/v1/wallet/withdrawals")
        .token(&token)
        .header("idempotency-key", "wd-2")
        .json(json!({
            "amount_minor": 10_000,
            "bank_account_id": bank_id,
            "pin": "2468"
        }))
        .await;
    req2.assert_created();
    let wd2_id = req2.json()["withdrawal"]["id"].as_i64().unwrap();

    app.post(format!("/api/v1/admin/withdrawals/{wd2_id}/reject"))
        .acting_as(&super_admin)
        .json(json!({ "reason": "IBAN verification mismatch" }))
        .await
        .assert_ok()
        .assert_json_path("withdrawal.status", "rejected");

    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 50_000);
    assert_eq!(get_user_withdrawal_hold(alice.id, "USD").await?.balance_minor, 0);

    // 3. Third withdrawal -> admin settles -> clearing + fee revenue credited
    let req3 = app
        .post("/api/v1/wallet/withdrawals")
        .token(&token)
        .header("idempotency-key", "wd-3")
        .json(json!({
            "amount_minor": 10_000,
            "bank_account_id": bank_id,
            "pin": "2468"
        }))
        .await;
    req3.assert_created();
    let wd3_id = req3.json()["withdrawal"]["id"].as_i64().unwrap();
    let hold_tx_id = req3.json()["withdrawal"]["hold_ledger_transaction_id"]
        .as_i64()
        .unwrap();

    app.post(format!("/api/v1/admin/withdrawals/{wd3_id}/complete"))
        .acting_as(&super_admin)
        .json(json!({ "bank_reference": "WIRE-2026-991" }))
        .await
        .assert_ok()
        .assert_json_path("withdrawal.status", "completed");

    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 39_800);
    assert_eq!(get_user_withdrawal_hold(alice.id, "USD").await?.balance_minor, 0);
    assert_eq!(
        get_system_account(AccountType::SystemWithdrawalClearing, "USD")
            .await?
            .balance_minor,
        10_000
    );
    assert_eq!(
        get_system_account(AccountType::SystemFeeRevenue, "USD")
            .await?
            .balance_minor,
        200
    );
    assert!(reconciliation::reconcile_all().await?.is_healthy);

    // Delete saved bank account
    app.delete(format!("/api/v1/wallet/bank-accounts/{bank_id}"))
        .token(&token)
        .await
        .assert_no_content();

    // Treasury summary, receipt JSON, and CSV statement download
    let treasury = app.get("/api/v1/admin/treasury/summary").acting_as(&super_admin).await;
    treasury.assert_ok();
    assert_eq!(treasury.json()["treasury"][0]["fee_revenue_minor"], 200);

    app.get(format!("/api/v1/wallet/transactions/{hold_tx_id}/receipt"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("receipt.transaction.id", hold_tx_id);

    let csv_res = app.get("/api/v1/wallet/statements/csv").token(&token).await;
    csv_res.assert_ok();
    let body = csv_res.text();
    assert!(body.starts_with(
        "date_utc,transaction_id,kind,account_type,direction,amount_minor,currency,balance_after_minor,description"
    ));
    assert!(body.contains("withdrawal_hold"));

    Ok(())
}

#[laravel::test]
async fn admin_freeze_blocks_outgoing_writes_but_allows_read_summary_until_unfrozen(
    app: Application,
) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let super_admin = User::factory().super_admin().create().await?;
    let alice = create!(User::factory() {
        username: "alice_frz",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;

    seed_usd(&alice, 20_000, "frz-seed").await?;
    let token = login_and_set_pin(&app, &alice, "1122").await;

    app.post(format!("/api/v1/admin/users/{}/freeze", alice.id))
        .acting_as(&super_admin)
        .json(json!({ "reason": "AML review pending" }))
        .await
        .assert_ok()
        .assert_json_path("user.status", "frozen");

    // Reads remain accessible
    app.get("/api/v1/wallet/summary")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("wallet.main_balance_minor", 20_000);

    // Writes blocked with 423 account_frozen
    app.post("/api/v1/wallet/withdrawals")
        .token(&token)
        .header("idempotency-key", "frz-wd")
        .json(json!({
            "amount_minor": 5_000,
            "bank_name": "Horizon",
            "account_holder_name": "Alice",
            "account_number": "123456",
            "pin": "1122"
        }))
        .await
        .assert_status(423)
        .assert_json_path("error", "account_frozen");

    app.post(format!("/api/v1/admin/users/{}/unfreeze", alice.id))
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_json_path("user.status", "active");

    // Writes succeed after unfreeze
    app.post("/api/v1/wallet/withdrawals")
        .token(&token)
        .header("idempotency-key", "unfrz-wd")
        .json(json!({
            "amount_minor": 5_000,
            "bank_name": "Horizon",
            "account_holder_name": "Alice",
            "account_number": "123456",
            "pin": "1122"
        }))
        .await
        .assert_created();

    Ok(())
}
