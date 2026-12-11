use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FriendshipStatus {
    Pending,
    Accepted,
    Declined,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    Text,
    PaymentRequest,
    PaymentCompleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentRequestStatus {
    Pending,
    Paid,
    Declined,
    Cancelled,
    Expired,
}

#[model]
pub struct Friendship {
    pub id: i64,
    pub user_low_id: i64,
    pub user_high_id: i64,
    pub requester_id: i64,
    #[default]
    pub status: FriendshipStatus,
    pub blocked_by_user_id: Option<i64>,
    pub responded_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Conversation {
    pub id: i64,
    pub user_low_id: i64,
    pub user_high_id: i64,
    pub last_message_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PaymentRequest {
    pub id: i64,
    pub conversation_id: i64,
    pub requester_user_id: i64,
    pub payer_user_id: i64,
    pub currency: String,
    pub amount_minor: i64,
    pub note: Option<String>,
    #[default]
    pub status: PaymentRequestStatus,
    pub transfer_id: Option<i64>,
    pub expires_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    pub responded_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Message {
    pub id: i64,
    pub conversation_id: i64,
    pub sender_user_id: i64,
    #[default]
    pub kind: MessageKind,
    pub body: String,
    pub payment_request_id: Option<i64>,
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,
}
