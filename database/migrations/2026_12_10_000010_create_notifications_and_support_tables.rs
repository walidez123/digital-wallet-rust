use laravel::db::{self, Driver, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_notifications", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind").length(64).index();
            table.string("title").length(160);
            table.text("body");
            table.jsonb("data_json").nullable();
            table.timestamp("read_at").nullable().index();
            table.timestamp("created_at").index();

            table.index(["user_id", "read_at", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("support_tickets", |table| {
            table.id();
            table.string("ticket_number").length(32).unique();
            table.foreign_id("user_id").constrained();
            table.big_integer("assigned_to_user_id").nullable().index();
            table.string("subject").length(160);
            table.string("category").length(32);
            table.string("priority").length(16).default("normal");
            table.string("status").length(24).default("open").index();
            table.timestamp("closed_at").nullable();
            table.timestamps();

            table.index(["user_id", "status"]);
            table.index(["status", "priority", "created_at"]);
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE support_tickets
                ADD CONSTRAINT fk_support_tickets_assignee FOREIGN KEY (assigned_to_user_id) REFERENCES users(id) ON DELETE SET NULL,
                ADD CONSTRAINT chk_support_tickets_category CHECK (category IN ('deposit', 'withdrawal', 'transfer', 'savings', 'account', 'security', 'other')),
                ADD CONSTRAINT chk_support_tickets_priority CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
                ADD CONSTRAINT chk_support_tickets_status CHECK (status IN ('open', 'in_progress', 'waiting_on_user', 'resolved', 'closed'))"
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("support_ticket_messages", |table| {
            table.id();
            table
                .foreign_id("support_ticket_id")
                .constrained()
                .cascade_on_delete();
            table.big_integer("sender_user_id").index();
            table.boolean("is_staff").default(false);
            table.boolean("is_internal_note").default(false);
            table.text("body");
            table.string("attachment_disk").length(32).nullable();
            table.string("attachment_path").length(255).nullable();
            table.string("attachment_mime").length(64).nullable();
            table.big_integer("attachment_size_bytes").nullable();
            table.timestamp("created_at").index();
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        db::query!(
            tx,
            "ALTER TABLE support_ticket_messages
                ADD CONSTRAINT fk_support_messages_sender FOREIGN KEY (sender_user_id) REFERENCES users(id)"
        )
        .statement()
        .await?;
    }

    Ok(())
}
