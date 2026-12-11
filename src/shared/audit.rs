use laravel::db;
use serde_json::Value;

pub struct AuditRecord {
    pub actor_user_id: Option<i64>,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub before_json: Option<Value>,
    pub after_json: Option<Value>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

pub async fn record(entry: AuditRecord) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    db::query!(
        "INSERT INTO audit_logs (
            actor_user_id, action, target_type, target_id,
            before_json, after_json, ip_address, user_agent, created_at
        ) VALUES (
            {entry.actor_user_id}, {entry.action}, {entry.target_type}, {entry.target_id},
            {entry.before_json}, {entry.after_json}, {entry.ip_address}, {entry.user_agent}, {now}
        )"
    )
    .insert()
    .await?;

    Ok(())
}
