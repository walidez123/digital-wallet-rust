use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    UserMain,
    UserSavings,
    UserWithdrawalHold,
    SystemDepositClearing,
    SystemWithdrawalClearing,
    SystemFeeRevenue,
    SystemInterestPool,
    SystemInterestRevenue,
    SystemFxClearing,
    SystemFxSpread,
}

impl AccountType {
    pub const SYSTEM_TYPES: [Self; 7] = [
        Self::SystemDepositClearing,
        Self::SystemWithdrawalClearing,
        Self::SystemFeeRevenue,
        Self::SystemInterestPool,
        Self::SystemInterestRevenue,
        Self::SystemFxClearing,
        Self::SystemFxSpread,
    ];

    pub fn is_system(self) -> bool {
        matches!(
            self,
            Self::SystemDepositClearing
                | Self::SystemWithdrawalClearing
                | Self::SystemFeeRevenue
                | Self::SystemInterestPool
                | Self::SystemInterestRevenue
                | Self::SystemFxClearing
                | Self::SystemFxSpread
        )
    }

    pub fn is_user_owned(self) -> bool {
        !self.is_system()
    }

    pub fn default_name(self) -> &'static str {
        match self {
            Self::UserMain => "Main Wallet",
            Self::UserSavings => "Savings Vault",
            Self::UserWithdrawalHold => "Withdrawal Hold",
            Self::SystemDepositClearing => "System Deposit Clearing",
            Self::SystemWithdrawalClearing => "System Withdrawal Clearing",
            Self::SystemFeeRevenue => "System Fee Revenue",
            Self::SystemInterestPool => "System Interest Pool",
            Self::SystemInterestRevenue => "System Interest Revenue",
            Self::SystemFxClearing => "System FX Clearing",
            Self::SystemFxSpread => "System FX Spread",
        }
    }

    /// Returns whether negative balances are prohibited (always true in our strict ledger)
    /// and classifies clearing vs liability/revenue for accounting clarity.
    pub fn category(self) -> AccountCategory {
        match self {
            Self::UserMain | Self::UserSavings | Self::UserWithdrawalHold => AccountCategory::Liability,
            Self::SystemFeeRevenue | Self::SystemInterestRevenue | Self::SystemFxSpread => AccountCategory::Revenue,
            Self::SystemDepositClearing
            | Self::SystemWithdrawalClearing
            | Self::SystemInterestPool
            | Self::SystemFxClearing => AccountCategory::Clearing,
        }
    }

    /// Credit-normal accounts increase on Credit and decrease on Debit.
    /// Debit-normal clearing/pool accounts increase on Debit and decrease on Credit.
    pub fn normal_side(self) -> EntryDirection {
        match self {
            Self::SystemDepositClearing | Self::SystemInterestPool => EntryDirection::Debit,
            Self::UserMain
            | Self::UserSavings
            | Self::UserWithdrawalHold
            | Self::SystemWithdrawalClearing
            | Self::SystemFeeRevenue
            | Self::SystemInterestRevenue
            | Self::SystemFxClearing
            | Self::SystemFxSpread => EntryDirection::Credit,
        }
    }

    pub fn allows_negative_balance(self) -> bool {
        matches!(self, Self::SystemFxClearing)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountCategory {
    Liability,
    Revenue,
    Clearing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    Active,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LedgerTransactionKind {
    Deposit,
    P2pTransfer,
    P2pCrossCurrencyTransfer,
    WithdrawalHold,
    WithdrawalComplete,
    WithdrawalRelease,
    SavingsFund,
    SavingsWithdraw,
    SavingsInterest,
    AdminAdjustment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EntryDirection {
    Debit,
    Credit,
}

#[model(table = "currencies")]
pub struct Currency {
    #[key]
    pub code: String,
    pub name: String,
    pub symbol: String,
    #[default]
    pub minor_unit_digits: i16,
    #[default]
    pub is_base: bool,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ExchangeRate {
    pub id: i64,
    pub base_currency: String,
    pub quote_currency: String,
    pub rate: Decimal,
    #[default]
    pub spread_bps: i32,
    #[default]
    pub is_active: bool,
    pub updated_by_user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ExchangeRateRevision {
    pub id: i64,
    pub exchange_rate_id: i64,
    pub base_currency: String,
    pub quote_currency: String,
    pub rate: Decimal,
    pub spread_bps: i32,
    pub changed_by_user_id: Option<i64>,
    pub reason: Option<String>,
    pub created_at: Timestamp,
}

#[model]
pub struct LedgerAccount {
    pub id: i64,
    pub account_type: AccountType,
    pub user_id: Option<i64>,
    pub currency: String,
    pub name: Option<String>,
    #[default]
    pub status: AccountStatus,
    #[default]
    pub balance_minor: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct LedgerTransaction {
    pub id: i64,
    pub idempotency_key: String,
    pub kind: LedgerTransactionKind,
    pub reference_type: Option<String>,
    pub reference_id: Option<i64>,
    pub description: Option<String>,
    pub metadata_json: Option<Value>,
    pub created_by_user_id: Option<i64>,
    pub created_at: Timestamp,
}

#[model]
pub struct LedgerEntry {
    pub id: i64,
    pub ledger_transaction_id: i64,
    pub ledger_account_id: i64,
    pub direction: EntryDirection,
    pub amount_minor: i64,
    pub currency: String,
    pub balance_after_minor: i64,
    pub created_at: Timestamp,
}
