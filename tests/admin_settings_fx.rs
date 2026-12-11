use app::models::User;
use app::modules::admin::permissions::seed_permissions_and_default_roles;
use app::modules::admin::settings;
use app::modules::ledger::models::AccountType;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_currencies_and_fx_quote_endpoints_support_direct_inverse_and_bridged_pairs(
    app: Application,
) -> laravel::Result<()> {
    let list = app.get("/api/v1/currencies").await;
    list.assert_ok();
    let list_json = list.json();
    let codes: Vec<&str> = list_json["currencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"USD"));
    assert!(codes.contains(&"EGP"));
    assert!(codes.contains(&"SAR"));

    // Direct: USD -> EGP (rate 50.0, spread 50 bps) => 1000 minor USD = 50000 gross, 49750 net, 250 spread
    let direct = app.get("/api/v1/fx/quote?from=USD&to=EGP&amount_minor=1000").await;
    direct.assert_ok();
    assert_eq!(direct.json()["quote"]["gross_converted_minor"], 50_000);
    assert_eq!(direct.json()["quote"]["to_amount_minor"], 49_750);
    assert_eq!(direct.json()["quote"]["spread_minor"], 250);

    // Inverse: EGP -> USD
    let inverse = app.get("/api/v1/fx/quote?from=EGP&to=USD&amount_minor=50000").await;
    inverse.assert_ok();
    assert_eq!(inverse.json()["quote"]["gross_converted_minor"], 1_000);

    // Bridged: EGP -> SAR via USD ($10.00 USD = 37.50 SAR = 3_750 minor)
    let bridged = app.get("/api/v1/fx/quote?from=EGP&to=SAR&amount_minor=50000").await;
    bridged.assert_ok();
    assert_eq!(bridged.json()["quote"]["gross_converted_minor"], 3_750);

    Ok(())
}

#[laravel::test]
async fn admin_can_manage_currencies_and_exchange_rates_with_revisions(app: Application) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let regular = User::factory().create().await?;
    let super_admin = User::factory().super_admin().create().await?;

    app.post("/api/v1/admin/currencies")
        .acting_as(&regular)
        .json(json!({ "code": "GBP", "name": "British Pound", "symbol": "£" }))
        .await
        .assert_forbidden();

    app.post("/api/v1/admin/currencies")
        .acting_as(&super_admin)
        .json(json!({
            "code": "gbp",
            "name": "British Pound",
            "symbol": "£",
            "minor_unit_digits": 2
        }))
        .await
        .assert_created()
        .assert_json_path("currency.code", "GBP");

    // System accounts should have been automatically provisioned for GBP
    let fee_gbp = app::modules::ledger::engine::get_system_account(AccountType::SystemFeeRevenue, "GBP").await?;
    assert_eq!(fee_gbp.currency, "GBP");

    // Base currency USD cannot be deactivated
    app.patch("/api/v1/admin/currencies/USD")
        .acting_as(&super_admin)
        .json(json!({ "is_active": false }))
        .await
        .assert_status(409);

    app.put("/api/v1/admin/exchange-rates")
        .acting_as(&super_admin)
        .json(json!({
            "base_currency": "USD",
            "quote_currency": "GBP",
            "rate": "0.79000000",
            "spread_bps": 40,
            "is_active": true,
            "reason": "Initial GBP rate"
        }))
        .await
        .assert_ok()
        .assert_json_path("exchange_rate.spread_bps", 40);

    app.put("/api/v1/admin/exchange-rates")
        .acting_as(&super_admin)
        .json(json!({
            "base_currency": "USD",
            "quote_currency": "GBP",
            "rate": "0.80000000",
            "spread_bps": 35,
            "is_active": true,
            "reason": "Daily market adjustment"
        }))
        .await
        .assert_ok()
        .assert_json_path("exchange_rate.spread_bps", 35);

    let revs = app
        .get("/api/v1/admin/exchange-rates/revisions")
        .acting_as(&super_admin)
        .await;
    revs.assert_ok();
    assert!(revs.json()["data"].as_array().unwrap().len() >= 2);

    Ok(())
}

#[laravel::test]
async fn admin_can_update_settings_and_invalidate_cache_with_revisions_and_audit(
    app: Application,
) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let regular = User::factory().create().await?;
    let super_admin = User::factory().super_admin().create().await?;

    app.get("/api/v1/admin/settings")
        .acting_as(&regular)
        .await
        .assert_forbidden();

    app.get("/api/v1/admin/settings")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_json_path("settings.slug", "default");

    // Warm cache first
    let initial = settings::get_settings().await?;
    assert_eq!(initial.p2p_fee_bps, 50);

    // Invalid bounds rejected (monthly < daily)
    app.patch("/api/v1/admin/settings")
        .acting_as(&super_admin)
        .json(json!({
            "daily_limit_usd_minor": 500_000,
            "monthly_limit_usd_minor": 100_000
        }))
        .await
        .assert_status(409);

    app.patch("/api/v1/admin/settings")
        .acting_as(&super_admin)
        .json(json!({
            "p2p_fee_bps": 75,
            "daily_limit_usd_minor": 200_000,
            "monthly_limit_usd_minor": 2_000_000,
            "reason": "Q4 fee schedule update"
        }))
        .await
        .assert_ok()
        .assert_json_path("settings.p2p_fee_bps", 75);

    // Cache must reflect the updated value immediately
    let refreshed = settings::get_settings().await?;
    assert_eq!(refreshed.p2p_fee_bps, 75);
    assert_eq!(refreshed.daily_limit_usd_minor, 200_000);

    let revisions = app
        .get("/api/v1/admin/settings/revisions")
        .acting_as(&super_admin)
        .await;
    revisions.assert_ok();
    assert_eq!(revisions.json()["data"].as_array().unwrap().len(), 1);

    let logs = app.get("/api/v1/admin/audit-logs").acting_as(&super_admin).await;
    logs.assert_ok();
    let has_settings_audit = logs.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["action"] == "admin.settings.updated");
    assert!(has_settings_audit);

    Ok(())
}

#[laravel::test]
async fn admin_with_treasury_permission_can_trigger_reconciliation(app: Application) -> laravel::Result<()> {
    seed_permissions_and_default_roles().await?;

    let regular = User::factory().create().await?;
    let super_admin = User::factory().super_admin().create().await?;

    app.get("/api/v1/admin/ledger/reconcile")
        .acting_as(&regular)
        .await
        .assert_forbidden();

    app.get("/api/v1/admin/ledger/reconcile")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_json_path("reconciliation.is_healthy", true);

    Ok(())
}
