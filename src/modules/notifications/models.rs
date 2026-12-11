use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model]
pub struct UserNotification {
    pub id: i64,
    pub user_id: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub data_json: Option<Value>,
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,
}
