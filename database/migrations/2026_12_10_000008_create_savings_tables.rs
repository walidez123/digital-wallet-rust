use laravel::db::{self, Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("savings_plans", |table| {
            table.id();
            table.string("slug").length(64).unique();
            table.string("name").length(100);
            table.text("description").nullable();
            table.string("payout_frequency").length(16);
            table.integer("annual_interest_rate_bps");
            table.integer("admin_share_bps");
            table.big_integer("min_balance_usd_minor").default(0);
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE savings_plans
                ADD CONSTRAINT chk_savings_plans_frequency CHECK (payout_frequency IN ('daily', 'weekly', 'monthly')),
                ADD CONSTRAINT chk_savings_plans_apy CHECK (annual_interest_rate_bps >= 0 AND annual_interest_rate_bps <= 10000),
                ADD CONSTRAINT chk_savings_plans_admin_share CHECK (admin_share_bps >= 0 AND admin_share_bps <= 10000),
                ADD CONSTRAINT chk_savings_plans_min_balance CHECK (min_balance_usd_minor >= 0)"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("savings_plan_currency_minimums", |table| {
            table.id();
            table
                .foreign_id("savings_plan_id")
                .constrained()
                .cascade_on_delete();
            table.string("currency").length(3);
            table.big_integer("min_balance_minor");
            table.timestamps();

            table.unique(["savings_plan_id", "currency"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE savings_plan_currency_minimums
                ADD CONSTRAINT fk_plan_min_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT chk_plan_min_non_negative CHECK (min_balance_minor >= 0)"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("savings_accounts", |table| {
            table.id();
            table.foreign_id("user_id").constrained();
            table.foreign_id("savings_plan_id").constrained();
            table.big_integer("ledger_account_id").unique();
            table.string("name").length(100);
            table.string("currency").length(3);
            table.string("status").length(20).default("active").index();
            table.timestamp("opened_at");
            table.timestamp("closed_at").nullable();
            table.timestamp("last_interest_paid_at").nullable();
            table.timestamp("next_payout_at").index();
            table.big_integer("total_interest_earned_minor").default(0);
            table.big_integer("total_admin_share_minor").default(0);
            table.timestamps();

            table.index(["user_id", "status"]);
            table.index(["status", "next_payout_at"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE savings_accounts
                ADD CONSTRAINT fk_savings_accounts_ledger FOREIGN KEY (ledger_account_id) REFERENCES ledger_accounts(id),
                ADD CONSTRAINT fk_savings_accounts_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT chk_savings_accounts_status CHECK (status IN ('active', 'closed')),
                ADD CONSTRAINT chk_savings_accounts_earned CHECK (total_interest_earned_minor >= 0),
                ADD CONSTRAINT chk_savings_accounts_admin_share CHECK (total_admin_share_minor >= 0)"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("savings_interest_payouts", |table| {
            table.id();
            table.foreign_id("savings_account_id").constrained();
            table.string("period_key").length(32);
            table.big_integer("principal_minor");
            table.integer("annual_rate_bps");
            table.integer("admin_share_bps");
            table.big_integer("gross_interest_minor");
            table.big_integer("user_net_minor");
            table.big_integer("admin_share_minor");
            table.string("currency").length(3);
            table.string("status").length(32);
            table.big_integer("ledger_transaction_id").nullable().unique();
            table.timestamp("created_at").index();

            table.unique(["savings_account_id", "period_key"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE savings_interest_payouts
                ADD CONSTRAINT fk_payouts_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT fk_payouts_ledger_tx FOREIGN KEY (ledger_transaction_id) REFERENCES ledger_transactions(id),
                ADD CONSTRAINT chk_payouts_principal CHECK (principal_minor >= 0),
                ADD CONSTRAINT chk_payouts_gross CHECK (gross_interest_minor >= 0),
                ADD CONSTRAINT chk_payouts_user_net CHECK (user_net_minor >= 0),
                ADD CONSTRAINT chk_payouts_admin_share CHECK (admin_share_minor >= 0),
                ADD CONSTRAINT chk_payouts_split_sum CHECK (user_net_minor + admin_share_minor = gross_interest_minor),
                ADD CONSTRAINT chk_payouts_status CHECK (status IN ('paid', 'skipped_below_min', 'skipped_zero_yield', 'skipped_account_frozen'))"
        )
        .statement()
        .await?;
    }

    db::query!(
        tx,
        "INSERT INTO savings_plans (
            slug,
            name,
            description,
            payout_frequency,
            annual_interest_rate_bps,
            admin_share_bps,
            min_balance_usd_minor,
            is_active,
            created_at,
            updated_at
        ) VALUES
            ('daily-flex', 'Daily Flex', 'Daily compounding savings vault with flexible instant withdrawals.', 'daily', 400, 2000, 5000, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('weekly-plus', 'Weekly Plus', 'Weekly compounding savings vault with balanced yield.', 'weekly', 550, 2000, 10000, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('monthly-growth', 'Monthly Growth', 'Higher-yield monthly compounding savings vault.', 'monthly', 750, 2000, 25000, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
        ON CONFLICT (slug) DO NOTHING"
    )
    .statement()
    .await?;

    Ok(())
}
