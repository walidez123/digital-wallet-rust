use laravel::db::{self, Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ledger_accounts", |table| {
            table.id();
            table.string("account_type").length(32).index();
            table.big_integer("user_id").nullable().index();
            table.string("currency").length(3).index();
            table.string("name").length(100).nullable();
            table.string("status").length(20).default("active");
            table.big_integer("balance_minor").default(0);
            table.timestamps();

            table.index(["user_id", "account_type", "currency"]);
            table.index(["account_type", "currency"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE ledger_accounts
                ADD CONSTRAINT fk_ledger_accounts_user FOREIGN KEY (user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_ledger_accounts_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT chk_ledger_accounts_non_negative CHECK (balance_minor >= 0 OR account_type = 'system_fx_clearing')"
        )
        .statement()
        .await?;

        db::query!(
            tx,
            "CREATE UNIQUE INDEX ledger_accounts_system_unique_idx
             ON ledger_accounts (account_type, currency)
             WHERE user_id IS NULL"
        )
        .statement()
        .await?;

        db::query!(
            tx,
            "CREATE UNIQUE INDEX ledger_accounts_user_core_unique_idx
             ON ledger_accounts (user_id, account_type, currency)
             WHERE user_id IS NOT NULL AND account_type IN ('user_main', 'user_withdrawal_hold')"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("ledger_transactions", |table| {
            table.id();
            table.string("idempotency_key").length(128).unique();
            table.string("kind").length(40).index();
            table.string("reference_type").length(64).nullable();
            table.big_integer("reference_id").nullable();
            table.text("description").nullable();
            table.jsonb("metadata_json").nullable();
            table.big_integer("created_by_user_id").nullable().index();
            table.timestamp("created_at").index();

            table.index(["reference_type", "reference_id"]);
        })
        .await?;

    tx.schema()
        .create("ledger_entries", |table| {
            table.id();
            table
                .foreign_id("ledger_transaction_id")
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("ledger_account_id")
                .constrained()
                .restrict_on_delete();
            table.string("direction").length(6);
            table.big_integer("amount_minor");
            table.string("currency").length(3);
            table.big_integer("balance_after_minor");
            table.timestamp("created_at").index();

            table.index(["ledger_transaction_id", "currency"]);
            table.index(["ledger_account_id", "created_at"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE ledger_entries
                ADD CONSTRAINT fk_ledger_entries_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT chk_ledger_entries_direction CHECK (direction IN ('debit', 'credit')),
                ADD CONSTRAINT chk_ledger_entries_positive CHECK (amount_minor > 0)"
        )
        .statement()
        .await?;

        // Ensure every entry matches its ledger_account's currency.
        db::query!(
            tx,
            "CREATE OR REPLACE FUNCTION enforce_ledger_entry_currency_match()
             RETURNS TRIGGER AS $$
             DECLARE
                 acct_currency VARCHAR(3);
             BEGIN
                 SELECT currency INTO acct_currency
                 FROM ledger_accounts
                 WHERE id = NEW.ledger_account_id;

                 IF acct_currency IS NULL THEN
                     RAISE EXCEPTION 'Ledger account % does not exist', NEW.ledger_account_id;
                 END IF;

                 IF acct_currency <> NEW.currency THEN
                     RAISE EXCEPTION 'Entry currency % does not match account currency %', NEW.currency, acct_currency;
                 END IF;

                 RETURN NEW;
             END;
             $$ LANGUAGE plpgsql"
        )
        .statement()
        .await?;

        db::query!(
            tx,
            "CREATE TRIGGER trg_ledger_entry_currency_match
             BEFORE INSERT ON ledger_entries
             FOR EACH ROW
             EXECUTE FUNCTION enforce_ledger_entry_currency_match()"
        )
        .statement()
        .await?;

        // Enforce per-(ledger_transaction_id, currency) debit == credit balance at commit time.
        db::query!(
            tx,
            "CREATE OR REPLACE FUNCTION enforce_ledger_tx_balanced()
             RETURNS TRIGGER AS $$
             DECLARE
                 tx_id BIGINT;
                 imbalance_count BIGINT;
                 entry_count BIGINT;
             BEGIN
                 tx_id := COALESCE(NEW.ledger_transaction_id, OLD.ledger_transaction_id);

                 SELECT COUNT(*) INTO entry_count
                 FROM ledger_entries
                 WHERE ledger_transaction_id = tx_id;

                 IF entry_count < 2 THEN
                     RAISE EXCEPTION 'Ledger transaction % must have at least 2 entries, found %', tx_id, entry_count;
                 END IF;

                 SELECT COUNT(*) INTO imbalance_count
                 FROM (
                     SELECT currency
                     FROM ledger_entries
                     WHERE ledger_transaction_id = tx_id
                     GROUP BY currency
                     HAVING
                         SUM(CASE WHEN direction = 'debit' THEN amount_minor ELSE 0 END)
                         <> SUM(CASE WHEN direction = 'credit' THEN amount_minor ELSE 0 END)
                         OR SUM(CASE WHEN direction = 'debit' THEN amount_minor ELSE 0 END) <= 0
                 ) unbalanced;

                 IF imbalance_count > 0 THEN
                     RAISE EXCEPTION 'Ledger transaction % is unbalanced for one or more currencies', tx_id;
                 END IF;

                 RETURN NULL;
             END;
             $$ LANGUAGE plpgsql"
        )
        .statement()
        .await?;

        db::query!(
            tx,
            "CREATE CONSTRAINT TRIGGER trg_ledger_tx_balanced
             AFTER INSERT OR UPDATE OR DELETE ON ledger_entries
             DEFERRABLE INITIALLY DEFERRED
             FOR EACH ROW
             EXECUTE FUNCTION enforce_ledger_tx_balanced()"
        )
        .statement()
        .await?;

        // Make ledger_transactions and ledger_entries strictly append-only.
        db::query!(
            tx,
            "CREATE OR REPLACE FUNCTION prevent_ledger_mutation()
             RETURNS TRIGGER AS $$
             BEGIN
                 RAISE EXCEPTION 'Financial ledger rows in % are immutable (% is forbidden)', TG_TABLE_NAME, TG_OP;
             END;
             $$ LANGUAGE plpgsql"
        )
        .statement()
        .await?;

        db::query!(
            tx,
            "CREATE TRIGGER trg_ledger_transactions_immutable
             BEFORE UPDATE OR DELETE ON ledger_transactions
             FOR EACH ROW
             EXECUTE FUNCTION prevent_ledger_mutation()"
        )
        .statement()
        .await?;

        db::query!(
            tx,
            "CREATE TRIGGER trg_ledger_entries_immutable
             BEFORE UPDATE OR DELETE ON ledger_entries
             FOR EACH ROW
             EXECUTE FUNCTION prevent_ledger_mutation()"
        )
        .statement()
        .await?;
    }

    Ok(())
}
