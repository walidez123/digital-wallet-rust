use app::models::User;
use app::modules::admin::permissions::seed_permissions_and_default_roles;
use app::modules::ledger::engine::{
    self, PostTransactionRequest, PostingLeg, ensure_user_main_wallet, get_system_account, get_user_main_wallet,
};
use app::modules::ledger::models::{AccountType, EntryDirection, LedgerTransactionKind};
use app::modules::ledger::reconciliation;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn seed_balance(user: &User, amount_minor: i64, key: &str) -> laravel::Result<()> {
    let wallet = ensure_user_main_wallet(user.id, &user.default_currency).await?;
    let clearing = get_system_account(AccountType::SystemDepositClearing, &user.default_currency).await?;
    engine::post_transaction(PostTransactionRequest {
        idempotency_key: key.to_owned(),
        kind: LedgerTransactionKind::Deposit,
        reference_type: None,
        reference_id: None,
        description: Some("Test seed".to_owned()),
        metadata_json: None,
        created_by_user_id: Some(user.id),
        legs: vec![
            PostingLeg {
                account_id: clearing.id,
                direction: EntryDirection::Debit,
                amount_minor,
                currency: user.default_currency.clone(),
            },
            PostingLeg {
                account_id: wallet.id,
                direction: EntryDirection::Credit,
                amount_minor,
                currency: user.default_currency.clone(),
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
async fn same_currency_p2p_transfer_by_username_or_mobile_collects_fee_and_deduplicates(
    app: Application,
) -> laravel::Result<()> {
    let alice = create!(User::factory() {
        username: "alice_usd",
        mobile: "+15551110001",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let bob = create!(User::factory() {
        username: "bob_usd",
        mobile: "+15551110002",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;

    seed_balance(&alice, 100_000, "p2p-seed-1").await?;
    let alice_token = login_and_set_pin(&app, &alice, "4829").await;

    // Self-transfer rejected
    app.post("/api/v1/wallet/transfers/quote")
        .token(&alice_token)
        .json(json!({ "recipient": "@alice_usd", "amount_minor": 10_000 }))
        .await
        .assert_forbidden()
        .assert_json_path("error", "self_action_forbidden");

    // Quote for $100.00 (10_000 minor) -> 50 bps fee = 50 minor -> total debit 10_050
    let quote = app
        .post("/api/v1/wallet/transfers/quote")
        .token(&alice_token)
        .json(json!({ "recipient": "@bob_usd", "amount_minor": 10_000 }))
        .await;
    quote.assert_ok();
    assert_eq!(quote.json()["quote"]["fee_minor"], 50);
    assert_eq!(quote.json()["quote"]["total_debit_minor"], 10_050);

    // Wrong PIN fails 422
    app.post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "xfer-wrong-pin")
        .json(json!({
            "recipient": "@bob_usd",
            "amount_minor": 10_000,
            "pin": "0000"
        }))
        .await
        .assert_status(422)
        .assert_json_path("error", "invalid_pin");

    // Valid transfer by @username
    let first = app
        .post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "xfer-same-1")
        .json(json!({
            "recipient": "@bob_usd",
            "amount_minor": 10_000,
            "pin": "4829",
            "note": "Dinner split"
        }))
        .await;
    first.assert_created();
    let tx_id = first.json()["transfer"]["id"].as_i64().unwrap();

    // Idempotency replay returns same transfer without double-debiting
    let replay = app
        .post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "xfer-same-1")
        .json(json!({
            "recipient": "@bob_usd",
            "amount_minor": 10_000,
            "pin": "4829"
        }))
        .await;
    replay.assert_created();
    assert_eq!(replay.json()["transfer"]["id"], tx_id);

    // Transfer by mobile number also works
    app.post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "xfer-mobile-2")
        .json(json!({
            "recipient": "+15551110002",
            "amount_minor": 5_000,
            "pin": "4829"
        }))
        .await
        .assert_created();

    // Alice: 100_000 - (10_000 + 50) - (5_000 + 25) = 84_925
    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 84_925);
    assert_eq!(get_user_main_wallet(bob.id, "USD").await?.balance_minor, 15_000);
    assert_eq!(
        get_system_account(AccountType::SystemFeeRevenue, "USD")
            .await?
            .balance_minor,
        75
    );
    assert!(reconciliation::reconcile_all().await?.is_healthy);

    Ok(())
}

#[laravel::test]
async fn cross_currency_p2p_transfer_enforces_drift_and_daily_monthly_limits_with_time_travel(
    app: Application,
) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let super_admin = User::factory().super_admin().create().await?;
    let alice = create!(User::factory() {
        username: "alice_fx",
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let nadia = create!(User::factory() {
        username: "nadia_egp",
        default_currency: "EGP",
        password: "Password123!",
    })
    .await?;

    seed_balance(&alice, 200_000, "fx-limit-seed").await?;
    let alice_token = login_and_set_pin(&app, &alice, "1357").await;

    // Set Alice custom limits: daily $50.00 (5_000), monthly $80.00 (8_000)
    app.patch(format!("/api/v1/admin/users/{}/limits", alice.id))
        .acting_as(&super_admin)
        .json(json!({
            "custom_daily_limit_minor": 5_000,
            "custom_monthly_limit_minor": 8_000
        }))
        .await
        .assert_ok();

    // Stale expected_rate beyond drift tolerance returns 409
    app.post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "fx-drift-fail")
        .json(json!({
            "recipient": "@nadia_egp",
            "amount_minor": 2_000,
            "pin": "1357",
            "expected_rate": "40.00000000"
        }))
        .await
        .assert_status(409)
        .assert_json_path("error", "rate_drift_exceeded");

    // Transfer $40.00 USD -> Nadia receives EGP (at 50.00 mid, 50 bps spread => 199_000 EGP minor = 1,990.00 EGP)
    app.post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "fx-day1-40")
        .json(json!({
            "recipient": "@nadia_egp",
            "amount_minor": 4_000,
            "pin": "1357",
            "expected_rate": "49.75000000"
        }))
        .await
        .assert_created();

    assert_eq!(get_user_main_wallet(nadia.id, "EGP").await?.balance_minor, 199_000);
    assert!(reconciliation::reconcile_all().await?.is_healthy);

    // Another $20.00 today exceeds daily limit (4_000 + 2_000 > 5_000)
    app.post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "fx-day1-over")
        .json(json!({
            "recipient": "@nadia_egp",
            "amount_minor": 2_000,
            "pin": "1357"
        }))
        .await
        .assert_status(422)
        .assert_json_path("error", "limit_exceeded");

    // Advance 1 day: daily limit resets, so $20.00 succeeds (monthly used becomes 6_000 / 8_000)
    app.travel(1.days());
    app.post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "fx-day2-20")
        .json(json!({
            "recipient": "@nadia_egp",
            "amount_minor": 2_000,
            "pin": "1357"
        }))
        .await
        .assert_created();

    // Advance another day: monthly limit (8_000) still blocks $30.00 (6_000 + 3_000 > 8_000)
    app.travel(1.days());
    app.post("/api/v1/wallet/transfers")
        .token(&alice_token)
        .header("idempotency-key", "fx-day3-monthly-over")
        .json(json!({
            "recipient": "@nadia_egp",
            "amount_minor": 3_000,
            "pin": "1357"
        }))
        .await
        .assert_status(422)
        .assert_json_path("error", "limit_exceeded");

    Ok(())
}
