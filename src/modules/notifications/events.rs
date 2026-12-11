use laravel::event::Event;
use serde_json::Value;

#[derive(Event)]
#[event(broadcast(name = "notification.created", private = "user.{user_id}"))]
pub struct UserNotificationCreated {
    pub id: i64,
    pub user_id: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub data: Option<Value>,
}
