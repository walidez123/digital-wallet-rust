use laravel::event::Event;

use crate::modules::social::models::MessageKind;

#[derive(Event)]
#[event(broadcast(name = "chat.message.created", private = "conversation.{conversation_id}"))]
pub struct ChatMessageBroadcast {
    pub conversation_id: i64,
    pub message_id: i64,
    pub sender_user_id: i64,
    pub kind: MessageKind,
    pub body: String,
    pub payment_request_id: Option<i64>,
}
