use laravel::model::{BelongsToMany, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::modules::identity::models::User;

#[model]
pub struct Role {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub is_system: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(table = "role_permissions")]
    pub permissions: BelongsToMany<Permission>,
    #[belongs_to_many(table = "user_roles")]
    pub users: BelongsToMany<User>,
}

#[model]
pub struct Permission {
    pub id: i64,
    pub key: String,
    pub group_name: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AuditLog {
    pub id: i64,
    pub actor_user_id: Option<i64>,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub before_json: Option<Value>,
    pub after_json: Option<Value>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
}
