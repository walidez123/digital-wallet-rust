use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DepositStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WithdrawalStatus {
    Pending,
    Completed,
    Rejected,
    Cancelled,
}

#[model]
pub struct UserBankAccount {
    pub id: i64,
    pub user_id: i64,
    pub bank_name: String,
    pub account_holder_name: String,
    pub account_number: String,
    pub iban: Option<String>,
    pub currency: String,
    #[default]
    pub is_default: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct BankDeposit {
    pub id: i64,
    pub user_id: i64,
    pub currency: String,
    pub amount_minor: i64,
    pub sender_bank_name: String,
    pub sender_account_name: String,
    pub transfer_reference: String,
    #[default]
    pub receipt_disk: String,
    pub receipt_path: String,
    pub receipt_mime: String,
    pub receipt_size_bytes: i64,
    pub receipt_sha256: String,
    #[default]
    pub status: DepositStatus,
    pub reviewed_by_user_id: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub rejection_reason: Option<String>,
    pub ledger_transaction_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Transfer {
    pub id: i64,
    pub idempotency_key: String,
    pub sender_user_id: i64,
    pub recipient_user_id: i64,
    pub sender_currency: String,
    pub recipient_currency: String,
    pub amount_minor: i64,
    pub fee_minor: i64,
    pub total_debit_minor: i64,
    pub recipient_amount_minor: i64,
    pub fx_rate_used: Option<Decimal>,
    #[default]
    pub fx_spread_bps: i32,
    #[default]
    pub fx_spread_minor: i64,
    pub base_amount_usd_minor: i64,
    pub note: Option<String>,
    #[default]
    pub status: TransferStatus,
    pub ledger_transaction_id: i64,
    pub created_at: Timestamp,
}

#[model]
pub struct WithdrawalRequest {
    pub id: i64,
    pub idempotency_key: String,
    pub user_id: i64,
    pub currency: String,
    pub amount_minor: i64,
    pub fee_minor: i64,
    pub total_hold_minor: i64,
    pub base_amount_usd_minor: i64,
    pub bank_name: String,
    pub account_holder_name: String,
    pub account_number: String,
    pub iban: Option<String>,
    #[default]
    pub status: WithdrawalStatus,
    pub bank_reference: Option<String>,
    pub rejection_reason: Option<String>,
    pub reviewed_by_user_id: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub hold_ledger_transaction_id: i64,
    pub settlement_ledger_transaction_id: Option<i64>,
    pub release_ledger_transaction_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
