use laravel::db::{self, Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("friendships", |table| {
            table.id();
            table.big_integer("user_low_id").index();
            table.big_integer("user_high_id").index();
            table.big_integer("requester_id");
            table.string("status").length(20).default("pending");
            table.big_integer("blocked_by_user_id").nullable();
            table.timestamp("responded_at").nullable();
            table.timestamps();

            table.unique(["user_low_id", "user_high_id"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE friendships
                ADD CONSTRAINT fk_friendships_low FOREIGN KEY (user_low_id) REFERENCES users(id) ON DELETE CASCADE,
                ADD CONSTRAINT fk_friendships_high FOREIGN KEY (user_high_id) REFERENCES users(id) ON DELETE CASCADE,
                ADD CONSTRAINT fk_friendships_requester FOREIGN KEY (requester_id) REFERENCES users(id) ON DELETE CASCADE,
                ADD CONSTRAINT fk_friendships_blocked_by FOREIGN KEY (blocked_by_user_id) REFERENCES users(id) ON DELETE SET NULL,
                ADD CONSTRAINT chk_friendships_canonical CHECK (user_low_id < user_high_id),
                ADD CONSTRAINT chk_friendships_status CHECK (status IN ('pending', 'accepted', 'declined', 'blocked'))"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("conversations", |table| {
            table.id();
            table.big_integer("user_low_id").index();
            table.big_integer("user_high_id").index();
            table.timestamp("last_message_at").nullable().index();
            table.timestamps();

            table.unique(["user_low_id", "user_high_id"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE conversations
                ADD CONSTRAINT fk_conversations_low FOREIGN KEY (user_low_id) REFERENCES users(id) ON DELETE CASCADE,
                ADD CONSTRAINT fk_conversations_high FOREIGN KEY (user_high_id) REFERENCES users(id) ON DELETE CASCADE,
                ADD CONSTRAINT chk_conversations_canonical CHECK (user_low_id < user_high_id)"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("payment_requests", |table| {
            table.id();
            table
                .foreign_id("conversation_id")
                .constrained()
                .cascade_on_delete();
            table.big_integer("requester_user_id").index();
            table.big_integer("payer_user_id").index();
            table.string("currency").length(3);
            table.big_integer("amount_minor");
            table.string("note").length(280).nullable();
            table.string("status").length(20).default("pending").index();
            table.big_integer("transfer_id").nullable().unique();
            table.timestamp("expires_at").nullable();
            table.timestamp("paid_at").nullable();
            table.timestamp("responded_at").nullable();
            table.timestamps();
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE payment_requests
                ADD CONSTRAINT fk_payment_requests_requester FOREIGN KEY (requester_user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_payment_requests_payer FOREIGN KEY (payer_user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_payment_requests_currency FOREIGN KEY (currency) REFERENCES currencies(code),
                ADD CONSTRAINT fk_payment_requests_transfer FOREIGN KEY (transfer_id) REFERENCES transfers(id),
                ADD CONSTRAINT chk_payment_requests_distinct CHECK (requester_user_id <> payer_user_id),
                ADD CONSTRAINT chk_payment_requests_amount CHECK (amount_minor > 0),
                ADD CONSTRAINT chk_payment_requests_status CHECK (status IN ('pending', 'paid', 'declined', 'cancelled', 'expired'))"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("messages", |table| {
            table.id();
            table
                .foreign_id("conversation_id")
                .constrained()
                .cascade_on_delete();
            table.big_integer("sender_user_id").index();
            table.string("kind").length(24).default("text");
            table.text("body");
            table.big_integer("payment_request_id").nullable();
            table.timestamp("read_at").nullable();
            table.timestamp("created_at").index();

            table.index(["conversation_id", "created_at"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE messages
                ADD CONSTRAINT fk_messages_sender FOREIGN KEY (sender_user_id) REFERENCES users(id),
                ADD CONSTRAINT fk_messages_payment_request FOREIGN KEY (payment_request_id) REFERENCES payment_requests(id),
                ADD CONSTRAINT chk_messages_kind CHECK (kind IN ('text', 'payment_request', 'payment_completed'))"
        )
        .statement()
        .await?;
    }

    Ok(())
}
