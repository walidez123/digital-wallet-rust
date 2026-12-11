use laravel::db::{self, Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_bank_accounts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("bank_name").length(120);
            table.string("account_holder_name").length(120);
            table.string("account_number").length(64);
            table.string("iban").length(64).nullable();
            table.string("currency").length(3);
            table.boolean("is_default").default(false);
            table.timestamps();

            table.index("user_id");
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE user_bank_accounts
                ADD CONSTRAINT fk_user_bank_accounts_currency FOREIGN KEY (currency) REFERENCES currencies(code)"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("bank_deposits", |table| {
            table.id();
            table.foreign_id("user_id").constrained();
            table.string("currency").length(3);
            table.big_integer("amount_minor");
            table.string("sender_bank_name").length(120);
            table.string("sender_account_name").length(120);
            table.string("transfer_reference").length(120);
            table.string("receipt_disk").length(32).default("receipts");
            table.string("receipt_path").length(255);
            table.string("receipt_mime").length(64);
            table.big_integer("receipt_size_bytes");
            table.string("receipt_sha256").length(64).index();
            table.string("status").length(20).default("pending").index();
            table.big_integer("reviewed_by_user_id").nullable();
            table.timestamp("reviewed_at").nullable();
            table.text("rejection_reason").nullable();
            table.big_integer("ledger_transaction_id").nullable().unique();
            table.timestamps();

            table.index(["user_id", "created_at"]);
            table.index(["status", "created_at"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE bank_deposits
                ADD CONSTRAINT fk_bank_deposits_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT fk_bank_deposits_reviewer FOREIGN KEY (reviewed_by_user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_bank_deposits_ledger_tx FOREIGN KEY (ledger_transaction_id) REFERENCES ledger_transactions(id),
                ADD CONSTRAINT chk_bank_deposits_amount CHECK (amount_minor > 0),
                ADD CONSTRAINT chk_bank_deposits_size CHECK (receipt_size_bytes > 0),
                ADD CONSTRAINT chk_bank_deposits_status CHECK (status IN ('pending', 'approved', 'rejected'))"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("transfers", |table| {
            table.id();
            table.string("idempotency_key").length(128).unique();
            table.big_integer("sender_user_id").index();
            table.big_integer("recipient_user_id").index();
            table.string("sender_currency").length(3);
            table.string("recipient_currency").length(3);
            table.big_integer("amount_minor");
            table.big_integer("fee_minor");
            table.big_integer("total_debit_minor");
            table.big_integer("recipient_amount_minor");
            table.decimal("fx_rate_used", 24, 8).nullable();
            table.integer("fx_spread_bps").default(0);
            table.big_integer("fx_spread_minor").default(0);
            table.big_integer("base_amount_usd_minor");
            table.string("note").length(280).nullable();
            table.string("status").length(20).default("completed");
            table.big_integer("ledger_transaction_id").unique();
            table.timestamp("created_at").index();

            table.index(["sender_user_id", "created_at"]);
            table.index(["recipient_user_id", "created_at"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE transfers
                ADD CONSTRAINT fk_transfers_sender FOREIGN KEY (sender_user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_transfers_recipient FOREIGN KEY (recipient_user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_transfers_sender_currency FOREIGN KEY (sender_currency) REFERENCES currencies(code),
                ADD CONSTRAINT fk_transfers_recipient_currency FOREIGN KEY (recipient_currency) REFERENCES currencies(code),
                ADD CONSTRAINT fk_transfers_ledger_tx FOREIGN KEY (ledger_transaction_id) REFERENCES ledger_transactions(id),
                ADD CONSTRAINT chk_transfers_distinct_users CHECK (sender_user_id <> recipient_user_id),
                ADD CONSTRAINT chk_transfers_amount CHECK (amount_minor > 0),
                ADD CONSTRAINT chk_transfers_fee CHECK (fee_minor >= 0),
                ADD CONSTRAINT chk_transfers_total_debit CHECK (total_debit_minor > 0),
                ADD CONSTRAINT chk_transfers_recipient_amount CHECK (recipient_amount_minor > 0),
                ADD CONSTRAINT chk_transfers_base_amount CHECK (base_amount_usd_minor > 0),
                ADD CONSTRAINT chk_transfers_status CHECK (status IN ('completed'))"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("withdrawal_requests", |table| {
            table.id();
            table.string("idempotency_key").length(128).unique();
            table.foreign_id("user_id").constrained();
            table.string("currency").length(3);
            table.big_integer("amount_minor");
            table.big_integer("fee_minor");
            table.big_integer("total_hold_minor");
            table.big_integer("base_amount_usd_minor");
            table.string("bank_name").length(120);
            table.string("account_holder_name").length(120);
            table.string("account_number").length(64);
            table.string("iban").length(64).nullable();
            table.string("status").length(20).default("pending").index();
            table.string("bank_reference").length(120).nullable();
            table.text("rejection_reason").nullable();
            table.big_integer("reviewed_by_user_id").nullable();
            table.timestamp("reviewed_at").nullable();
            table.big_integer("hold_ledger_transaction_id").unique();
            table.big_integer("settlement_ledger_transaction_id").nullable().unique();
            table.big_integer("release_ledger_transaction_id").nullable().unique();
            table.timestamps();

            table.index(["user_id", "created_at"]);
            table.index(["status", "created_at"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE withdrawal_requests
                ADD CONSTRAINT fk_withdrawals_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT fk_withdrawals_reviewer FOREIGN KEY (reviewed_by_user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_withdrawals_hold_tx FOREIGN KEY (hold_ledger_transaction_id) REFERENCES ledger_transactions(id),
                ADD CONSTRAINT fk_withdrawals_settlement_tx FOREIGN KEY (settlement_ledger_transaction_id) REFERENCES ledger_transactions(id),
                ADD CONSTRAINT fk_withdrawals_release_tx FOREIGN KEY (release_ledger_transaction_id) REFERENCES ledger_transactions(id),
                ADD CONSTRAINT chk_withdrawals_amount CHECK (amount_minor > 0),
                ADD CONSTRAINT chk_withdrawals_fee CHECK (fee_minor >= 0),
                ADD CONSTRAINT chk_withdrawals_total_hold CHECK (total_hold_minor > 0),
                ADD CONSTRAINT chk_withdrawals_base_amount CHECK (base_amount_usd_minor > 0),
                ADD CONSTRAINT chk_withdrawals_status CHECK (status IN ('pending', 'completed', 'rejected', 'cancelled'))"
        )
        .statement()
        .await?;
    }

    Ok(())
}
