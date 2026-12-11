use laravel::db::{self, Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("currencies", |table| {
            table.string("code").length(3).primary();
            table.string("name").length(64);
            table.string("symbol").length(8);
            table.small_integer("minor_unit_digits").default(2);
            table.boolean("is_base").default(false);
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "CREATE UNIQUE INDEX currencies_single_base_idx ON currencies (is_base) WHERE is_base = TRUE"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("exchange_rates", |table| {
            table.id();
            table.string("base_currency").length(3);
            table.string("quote_currency").length(3);
            table.decimal("rate", 24, 8);
            table.integer("spread_bps").default(0);
            table.boolean("is_active").default(true);
            table.big_integer("updated_by_user_id").nullable();
            table.timestamps();

            table.unique(["base_currency", "quote_currency"]);
            table.index(["quote_currency", "base_currency"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE exchange_rates
                ADD CONSTRAINT fk_exchange_rates_base FOREIGN KEY (base_currency) REFERENCES currencies(code),
                ADD CONSTRAINT fk_exchange_rates_quote FOREIGN KEY (quote_currency) REFERENCES currencies(code),
                ADD CONSTRAINT chk_exchange_rates_diff_currency CHECK (base_currency <> quote_currency),
                ADD CONSTRAINT chk_exchange_rates_positive CHECK (rate > 0),
                ADD CONSTRAINT chk_exchange_rates_spread CHECK (spread_bps >= 0 AND spread_bps <= 2000)"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("exchange_rate_revisions", |table| {
            table.id();
            table
                .foreign_id("exchange_rate_id")
                .constrained()
                .cascade_on_delete();
            table.string("base_currency").length(3);
            table.string("quote_currency").length(3);
            table.decimal("rate", 24, 8);
            table.integer("spread_bps");
            table.big_integer("changed_by_user_id").nullable().index();
            table.text("reason").nullable();
            table.timestamp("created_at").index();
        })
        .await?;

    // Seed baseline currencies and initial FX rates relative to USD.
    db::query!(
        tx,
        "INSERT INTO currencies (code, name, symbol, minor_unit_digits, is_base, is_active, created_at, updated_at)
         VALUES
            ('USD', 'US Dollar', '$', 2, TRUE, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('EGP', 'Egyptian Pound', 'E£', 2, FALSE, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('SAR', 'Saudi Riyal', 'SAR', 2, FALSE, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('AED', 'UAE Dirham', 'AED', 2, FALSE, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('EUR', 'Euro', '€', 2, FALSE, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
         ON CONFLICT (code) DO NOTHING"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "INSERT INTO exchange_rates (base_currency, quote_currency, rate, spread_bps, is_active, created_at, updated_at)
         VALUES
            ('USD', 'EGP', 50.00000000, 50, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('USD', 'SAR', 3.75000000, 25, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('USD', 'AED', 3.67250000, 25, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP),
            ('USD', 'EUR', 0.92000000, 30, TRUE, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
         ON CONFLICT (base_currency, quote_currency) DO NOTHING"
    )
    .statement()
    .await?;

    Ok(())
}
