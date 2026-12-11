use laravel::db::{self, Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("wallet_settings", |table| {
            table.id();
            table.string("slug").length(32).unique();
            table.integer("p2p_fee_bps").default(50);
            table.integer("withdrawal_fee_bps").default(100);
            table.big_integer("withdrawal_fixed_fee_minor").default(100);
            table.big_integer("daily_limit_usd_minor").default(100_000);
            table.big_integer("monthly_limit_usd_minor").default(1_000_000);
            table.integer("savings_default_apy_bps").default(500);
            table.integer("admin_interest_share_bps").default(2000);
            table.big_integer("savings_min_balance_usd_minor").default(1_000);
            table.jsonb("deposit_bank_accounts_json");
            table.big_integer("updated_by_user_id").nullable();
            table.timestamps();
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE wallet_settings
                ADD CONSTRAINT chk_settings_p2p_fee CHECK (p2p_fee_bps >= 0 AND p2p_fee_bps <= 5000),
                ADD CONSTRAINT chk_settings_withdrawal_fee CHECK (withdrawal_fee_bps >= 0 AND withdrawal_fee_bps <= 5000),
                ADD CONSTRAINT chk_settings_withdrawal_fixed CHECK (withdrawal_fixed_fee_minor >= 0),
                ADD CONSTRAINT chk_settings_daily_limit CHECK (daily_limit_usd_minor >= 0),
                ADD CONSTRAINT chk_settings_monthly_limit CHECK (monthly_limit_usd_minor >= daily_limit_usd_minor),
                ADD CONSTRAINT chk_settings_savings_apy CHECK (savings_default_apy_bps >= 0 AND savings_default_apy_bps <= 10000),
                ADD CONSTRAINT chk_settings_admin_share CHECK (admin_interest_share_bps >= 0 AND admin_interest_share_bps <= 10000),
                ADD CONSTRAINT chk_settings_savings_min CHECK (savings_min_balance_usd_minor >= 0)"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("wallet_setting_revisions", |table| {
            table.id();
            table
                .foreign_id("wallet_setting_id")
                .constrained()
                .cascade_on_delete();
            table.jsonb("snapshot_json");
            table.big_integer("changed_by_user_id").nullable().index();
            table.text("reason").nullable();
            table.timestamp("created_at").index();
        })
        .await?;

    let default_banks = serde_json::json!([
        {
            "bank_name": "Horizon National Bank",
            "account_name": "VaultPay Clearing Ltd",
            "account_number": "100200300400",
            "iban": "US00HORZ100200300400",
            "currency": "USD"
        },
        {
            "bank_name": "Nile Commercial Bank",
            "account_name": "VaultPay Egypt Clearing",
            "account_number": "200300400500",
            "iban": "EG380002000156789012345678901",
            "currency": "EGP"
        }
    ]);

    db::query!(
        tx,
        "INSERT INTO wallet_settings (
            slug,
            p2p_fee_bps,
            withdrawal_fee_bps,
            withdrawal_fixed_fee_minor,
            daily_limit_usd_minor,
            monthly_limit_usd_minor,
            savings_default_apy_bps,
            admin_interest_share_bps,
            savings_min_balance_usd_minor,
            deposit_bank_accounts_json,
            created_at,
            updated_at
        ) VALUES (
            'default',
            50,
            100,
            100,
            100000,
            1000000,
            500,
            2000,
            1000,
            {default_banks},
            CURRENT_TIMESTAMP,
            CURRENT_TIMESTAMP
        )
        ON CONFLICT (slug) DO NOTHING"
    )
    .statement()
    .await?;

    Ok(())
}
