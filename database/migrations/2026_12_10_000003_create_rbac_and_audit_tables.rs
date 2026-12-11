use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("slug").length(64).unique();
            table.string("name").length(100);
            table.text("description").nullable();
            table.boolean("is_system").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("permissions", |table| {
            table.id();
            table.string("key").length(64).unique();
            table.string("group_name").length(64);
            table.text("description").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("role_permissions", |table| {
            table.id();
            table.foreign_id("role_id").constrained().cascade_on_delete();
            table.foreign_id("permission_id").constrained().cascade_on_delete();

            table.unique(["role_id", "permission_id"]);
        })
        .await?;

    tx.schema()
        .create("user_roles", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("role_id").constrained().cascade_on_delete();

            table.unique(["user_id", "role_id"]);
        })
        .await?;

    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.big_integer("actor_user_id").nullable().index();
            table.string("action").length(100).index();
            table.string("target_type").length(64).nullable();
            table.string("target_id").length(64).nullable();
            table.jsonb("before_json").nullable();
            table.jsonb("after_json").nullable();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.timestamp("created_at").index();
        })
        .await
}
