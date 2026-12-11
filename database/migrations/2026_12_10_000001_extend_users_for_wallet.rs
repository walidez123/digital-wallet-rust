use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("username").unique();
            table.string("mobile").unique();
            table.char("default_currency").length(3).default("USD");
            table.string("transaction_pin_hash").nullable();
            table.integer("pin_failed_attempts").default(0);
            table.timestamp("pin_locked_until").nullable();
            table.boolean("is_super_admin").default(false);
            table.string("status").length(20).default("active");
            table.timestamp("frozen_at").nullable();
            table.text("frozen_reason").nullable();
            table.big_integer("frozen_by_user_id").nullable();
            table.timestamp("deactivated_at").nullable();
            table.big_integer("custom_daily_limit_minor").nullable();
            table.big_integer("custom_monthly_limit_minor").nullable();
            table.string("locale").length(5).default("en");
            table.string("theme").length(16).default("system");

            table.index(["status"]);
            table.index(["is_super_admin"]);
        })
        .await
}
