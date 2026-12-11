use app::models::User;
use app::modules::admin::permissions::seed_permissions_and_default_roles;
use app::modules::admin::wallet_ops;
use app::modules::identity::actions::RequestContext;
use app::modules::ledger::engine::{
    self, PostTransactionRequest, PostingLeg, ensure_user_main_wallet, get_system_account, get_user_main_wallet,
};
use app::modules::ledger::models::{AccountType, EntryDirection, LedgerTransactionKind};
use app::modules::ledger::reconciliation;
use app::modules::savings::interest;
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
        description: Some("Savings test deposit".to_owned()),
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

#[laravel::test]
async fn users_can_open_multiple_custom_vaults_fund_withdraw_penalty_free_and_close(
    app: Application,
) -> laravel::Result<()> {
    let alice = create!(User::factory() {
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;
    let nadia = create!(User::factory() {
        default_currency: "EGP",
        password: "Password123!",
    })
    .await?;

    seed_balance(&alice, 100_000, "sav-seed-usd").await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": alice.email, "password": "Password123!" }))
        .await;
    let token = login.json()["token"].as_str().unwrap().to_owned();

    // USD plans have USD minimums; EGP user sees FX-converted minimums
    let usd_plans = app.get("/api/v1/savings/plans").token(&token).await;
    usd_plans.assert_ok();
    let usd_list = usd_plans.json()["plans"].as_array().unwrap().clone();
    assert_eq!(usd_list.len(), 3);
    assert_eq!(usd_list[0]["effective_min_balance_minor"], 5_000);

    let egp_plans = app.get("/api/v1/savings/plans").acting_as(&nadia).await;
    egp_plans.assert_ok();
    assert_eq!(egp_plans.json()["plans"][0]["effective_min_balance_minor"], 250_000);

    let daily_plan_id = usd_list[0]["plan"]["id"].as_i64().unwrap();
    let monthly_plan_id = usd_list[2]["plan"]["id"].as_i64().unwrap();

    // Open two custom-named vaults
    let v1 = app
        .post("/api/v1/savings/accounts")
        .token(&token)
        .header("idempotency-key", "open-v1")
        .json(json!({
            "savings_plan_id": daily_plan_id,
            "name": "Emergency Fund",
            "initial_deposit_minor": 30_000
        }))
        .await;
    v1.assert_created().assert_json_path("account.balance_minor", 30_000);
    let v1_id = v1.json()["account"]["account"]["id"].as_i64().unwrap();

    let v2 = app
        .post("/api/v1/savings/accounts")
        .token(&token)
        .json(json!({
            "savings_plan_id": monthly_plan_id,
            "name": "Car Goal"
        }))
        .await;
    v2.assert_created().assert_json_path("account.balance_minor", 0);
    let v2_id = v2.json()["account"]["account"]["id"].as_i64().unwrap();

    // Fund Car Goal and withdraw partially with zero penalty
    app.post(format!("/api/v1/savings/accounts/{v2_id}/fund"))
        .token(&token)
        .header("idempotency-key", "fund-v2")
        .json(json!({ "amount_minor": 20_000 }))
        .await
        .assert_ok()
        .assert_json_path("account.balance_minor", 20_000);

    app.post(format!("/api/v1/savings/accounts/{v2_id}/withdraw"))
        .token(&token)
        .header("idempotency-key", "wd-v2")
        .json(json!({ "amount_minor": 5_000 }))
        .await
        .assert_ok()
        .assert_json_path("account.balance_minor", 15_000);

    // Wallet summary cleanly separates Main Wallet vs Savings total
    app.get("/api/v1/wallet/summary")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("wallet.main_balance_minor", 55_000)
        .assert_json_path("wallet.savings_total_minor", 45_000);

    // Positive savings balance blocks self-deactivation
    app.post("/api/v1/me/deactivate")
        .token(&token)
        .json(json!({ "password": "Password123!" }))
        .await
        .assert_status(422)
        .assert_json_path("error", "deactivation_blocked");

    // Closing v1 sweeps remaining balance back to Main Wallet
    app.post(format!("/api/v1/savings/accounts/{v1_id}/close"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("account.account.status", "closed")
        .assert_json_path("account.balance_minor", 0);

    assert_eq!(get_user_main_wallet(alice.id, "USD").await?.balance_minor, 85_000);
    assert!(reconciliation::reconcile_all().await?.is_healthy);

    Ok(())
}

#[laravel::test]
async fn interest_accrual_respects_minimums_frequencies_admin_share_idempotency_and_freeze(
    app: Application,
) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let super_admin = User::factory().super_admin().create().await?;
    let alice = create!(User::factory() {
        default_currency: "USD",
        password: "Password123!",
    })
    .await?;

    // Seed $3,000.00 USD (covers $100 + $500 + $1,000 + $1,000 vaults)
    seed_balance(&alice, 300_000, "int-seed-1").await?;

    // Create high-rate plans for clean exact integer yields across Daily/Weekly/Monthly
    let daily_plan = app
        .post("/api/v1/admin/savings/plans")
        .acting_as(&super_admin)
        .json(json!({
            "slug": "test-daily-730",
            "name": "Test Daily 7.3%",
            "payout_frequency": "daily",
            "annual_interest_rate_bps": 730,
            "admin_share_bps": 2000,
            "min_balance_usd_minor": 50_000
        }))
        .await;
    daily_plan.assert_created();
    let daily_id = daily_plan.json()["plan"]["id"].as_i64().unwrap();

    let weekly_plan = app
        .post("/api/v1/admin/savings/plans")
        .acting_as(&super_admin)
        .json(json!({
            "slug": "test-weekly-730",
            "name": "Test Weekly 7.3%",
            "payout_frequency": "weekly",
            "annual_interest_rate_bps": 730,
            "admin_share_bps": 2000,
            "min_balance_usd_minor": 10_000
        }))
        .await;
    weekly_plan.assert_created();
    let weekly_id = weekly_plan.json()["plan"]["id"].as_i64().unwrap();

    let monthly_plan = app
        .post("/api/v1/admin/savings/plans")
        .acting_as(&super_admin)
        .json(json!({
            "slug": "test-monthly-600",
            "name": "Test Monthly 6%",
            "payout_frequency": "monthly",
            "annual_interest_rate_bps": 600,
            "admin_share_bps": 2000,
            "min_balance_usd_minor": 10_000
        }))
        .await;
    monthly_plan.assert_created();
    let monthly_id = monthly_plan.json()["plan"]["id"].as_i64().unwrap();

    // Non-admin cannot create plans or set minimums
    app.post("/api/v1/admin/savings/plans")
        .acting_as(&alice)
        .json(json!({
            "slug": "unauth-plan",
            "name": "Blocked",
            "payout_frequency": "daily",
            "annual_interest_rate_bps": 100,
            "admin_share_bps": 0,
            "min_balance_usd_minor": 0
        }))
        .await
        .assert_forbidden();

    // Admin currency minimum override
    app.put(format!("/api/v1/admin/savings/plans/{daily_id}/minimums/EGP"))
        .acting_as(&super_admin)
        .json(json!({ "min_balance_minor": 100_000 }))
        .await
        .assert_ok()
        .assert_json_path("minimum.min_balance_minor", 100_000);

    // Below-minimum vault ($100.00 < $500.00 min) + $1,000.00 Weekly + $1,000.00 Monthly + $500.00 Daily
    let below_vault = app
        .post("/api/v1/savings/accounts")
        .acting_as(&alice)
        .json(json!({
            "savings_plan_id": daily_id,
            "name": "Below Min",
            "initial_deposit_minor": 10_000
        }))
        .await;
    below_vault.assert_created();
    let below_id = below_vault.json()["account"]["account"]["id"].as_i64().unwrap();

    let qual_daily = app
        .post("/api/v1/savings/accounts")
        .acting_as(&alice)
        .json(json!({
            "savings_plan_id": daily_id,
            "name": "Daily Saver",
            "initial_deposit_minor": 50_000
        }))
        .await;
    qual_daily.assert_created();
    let qual_daily_id = qual_daily.json()["account"]["account"]["id"].as_i64().unwrap();

    let qual_weekly = app
        .post("/api/v1/savings/accounts")
        .acting_as(&alice)
        .json(json!({
            "savings_plan_id": weekly_id,
            "name": "Weekly Saver",
            "initial_deposit_minor": 100_000
        }))
        .await;
    qual_weekly.assert_created();
    let qual_weekly_id = qual_weekly.json()["account"]["account"]["id"].as_i64().unwrap();

    let qual_monthly = app
        .post("/api/v1/savings/accounts")
        .acting_as(&alice)
        .json(json!({
            "savings_plan_id": monthly_id,
            "name": "Monthly Saver",
            "initial_deposit_minor": 100_000
        }))
        .await;
    qual_monthly.assert_created();
    let qual_monthly_id = qual_monthly.json()["account"]["account"]["id"].as_i64().unwrap();

    // Travel 1 day -> Daily payouts run ($500.00 * 730 / 3_650_000 = 10 gross -> 8 user net, 2 admin share)
    app.travel(1.days());
    let run1 = app.post("/api/v1/admin/savings/accrue").acting_as(&super_admin).await;
    run1.assert_ok();
    assert_eq!(run1.json()["accrual"]["payouts_paid"], 1);
    assert_eq!(run1.json()["accrual"]["payouts_skipped"], 1);
    assert_eq!(run1.json()["accrual"]["total_user_net_minor"], 8);
    assert_eq!(run1.json()["accrual"]["total_admin_share_minor"], 2);

    // Repeating accrual immediately is a no-op (idempotent)
    let repeat = interest::process_due_accruals().await?;
    assert_eq!(repeat.payouts_paid, 0);

    // Verify below-min vault logged skipped_below_min
    let below_payouts = app
        .get(format!("/api/v1/savings/accounts/{below_id}/payouts"))
        .acting_as(&alice)
        .await;
    below_payouts.assert_ok();
    assert_eq!(below_payouts.json()["data"][0]["status"], "skipped_below_min");

    // Advance +6 days (total 7 days): Weekly Saver triggers (140 gross -> 112 user net, 28 admin share)
    app.travel(6.days());
    let run2 = interest::process_due_accruals().await?;
    assert!(run2.payouts_paid >= 1);

    let weekly_view = app
        .get(format!("/api/v1/savings/accounts/{qual_weekly_id}"))
        .acting_as(&alice)
        .await;
    weekly_view.assert_ok();
    assert_eq!(weekly_view.json()["account"]["balance_minor"], 100_112);

    // Advance 1 month: Monthly Saver triggers (500 gross -> 400 user net, 100 admin share)
    app.travel(1.month());
    interest::process_due_accruals().await?;
    let monthly_view = app
        .get(format!("/api/v1/savings/accounts/{qual_monthly_id}"))
        .acting_as(&alice)
        .await;
    monthly_view.assert_ok();
    assert!(monthly_view.json()["account"]["balance_minor"].as_i64().unwrap() >= 100_400);

    // Freeze Alice -> writes blocked (423) and next accrual logs skipped_account_frozen
    let alice_row = User::find_or_fail(alice.id).await?;
    wallet_ops::freeze_user(
        &super_admin,
        alice_row,
        "Freeze check".to_owned(),
        RequestContext {
            ip_address: None,
            user_agent: None,
        },
    )
    .await?;

    let frozen_alice = User::find_or_fail(alice.id).await?;
    app.post(format!("/api/v1/savings/accounts/{qual_daily_id}/fund"))
        .acting_as(&frozen_alice)
        .header("idempotency-key", "frozen-fund")
        .json(json!({ "amount_minor": 100 }))
        .await
        .assert_status(423)
        .assert_json_path("error", "account_frozen");

    app.travel(1.days());
    interest::process_due_accruals().await?;
    let daily_payouts = app
        .get(format!("/api/v1/savings/accounts/{qual_daily_id}/payouts"))
        .acting_as(&frozen_alice)
        .await;
    daily_payouts.assert_ok();
    assert_eq!(daily_payouts.json()["data"][0]["status"], "skipped_account_frozen");

    // Check treasury interest revenue and full ledger reconciliation
    let treasury = app.get("/api/v1/admin/treasury/summary").acting_as(&super_admin).await;
    treasury.assert_ok();
    assert!(
        treasury.json()["treasury"][0]["interest_revenue_minor"]
            .as_i64()
            .unwrap()
            >= 130
    );
    assert!(reconciliation::reconcile_all().await?.is_healthy);

    Ok(())
}
