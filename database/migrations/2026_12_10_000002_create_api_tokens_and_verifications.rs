use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("personal_access_tokens", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.char("token_hash").length(64).unique();
            table.timestamp("last_used_at").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.timestamps();

            table.index(["user_id", "revoked_at"]);
        })
        .await?;

    tx.schema()
        .create("verification_codes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("purpose").length(32);
            table.char("code_hash").length(64);
            table.timestamp("expires_at");
            table.timestamp("consumed_at").nullable();
            table.timestamp("created_at");

            table.index(["user_id", "purpose"]);
            table.index(["code_hash"]);
        })
        .await
}
