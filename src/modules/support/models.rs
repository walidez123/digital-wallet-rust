use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TicketCategory {
    Deposit,
    Withdrawal,
    Transfer,
    Savings,
    Account,
    Security,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TicketPriority {
    Low,
    Normal,
    High,
    Urgent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TicketStatus {
    Open,
    InProgress,
    WaitingOnUser,
    Resolved,
    Closed,
}

#[model]
pub struct SupportTicket {
    pub id: i64,
    pub ticket_number: String,
    pub user_id: i64,
    pub assigned_to_user_id: Option<i64>,
    pub subject: String,
    pub category: TicketCategory,
    #[default]
    pub priority: TicketPriority,
    #[default]
    pub status: TicketStatus,
    pub closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct SupportTicketMessage {
    pub id: i64,
    pub support_ticket_id: i64,
    pub sender_user_id: i64,
    #[default]
    pub is_staff: bool,
    #[default]
    pub is_internal_note: bool,
    pub body: String,
    pub attachment_disk: Option<String>,
    pub attachment_path: Option<String>,
    pub attachment_mime: Option<String>,
    pub attachment_size_bytes: Option<i64>,
    pub created_at: Timestamp,
}
