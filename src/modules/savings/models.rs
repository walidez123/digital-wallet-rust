use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PayoutFrequency {
    Daily,
    Weekly,
    Monthly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SavingsAccountStatus {
    Active,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InterestPayoutStatus {
    Paid,
    SkippedBelowMin,
    SkippedZeroYield,
    SkippedAccountFrozen,
}

#[model]
pub struct SavingsPlan {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub payout_frequency: PayoutFrequency,
    pub annual_interest_rate_bps: i32,
    pub admin_share_bps: i32,
    #[default]
    pub min_balance_usd_minor: i64,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct SavingsPlanCurrencyMinimum {
    pub id: i64,
    pub savings_plan_id: i64,
    pub currency: String,
    pub min_balance_minor: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct SavingsAccount {
    pub id: i64,
    pub user_id: i64,
    pub savings_plan_id: i64,
    pub ledger_account_id: i64,
    pub name: String,
    pub currency: String,
    #[default]
    pub status: SavingsAccountStatus,
    pub opened_at: Timestamp,
    pub closed_at: Option<Timestamp>,
    pub last_interest_paid_at: Option<Timestamp>,
    pub next_payout_at: Timestamp,
    #[default]
    pub total_interest_earned_minor: i64,
    #[default]
    pub total_admin_share_minor: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct SavingsInterestPayout {
    pub id: i64,
    pub savings_account_id: i64,
    pub period_key: String,
    pub principal_minor: i64,
    pub annual_rate_bps: i32,
    pub admin_share_bps: i32,
    pub gross_interest_minor: i64,
    pub user_net_minor: i64,
    pub admin_share_minor: i64,
    pub currency: String,
    pub status: InterestPayoutStatus,
    pub ledger_transaction_id: Option<i64>,
    pub created_at: Timestamp,
}
