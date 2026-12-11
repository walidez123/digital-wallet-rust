use std::collections::BTreeMap;

use laravel::db::{self, FromRow};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::modules::ledger::models::{EntryDirection, LedgerAccount};
use crate::shared::DomainError;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnbalancedTransactionIssue {
    pub ledger_transaction_id: i64,
    pub currency: String,
    pub total_debits: i64,
    pub total_credits: i64,
    pub entry_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountBalanceMismatch {
    pub account_id: i64,
    pub currency: String,
    pub stored_balance_minor: i64,
    pub expected_balance_minor: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CurrencyEquationImbalance {
    pub currency: String,
    pub credit_normal_total_minor: i64,
    pub debit_normal_total_minor: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReconciliationReport {
    pub checked_at: Timestamp,
    pub accounts_checked: usize,
    pub unbalanced_transactions: Vec<UnbalancedTransactionIssue>,
    pub account_mismatches: Vec<AccountBalanceMismatch>,
    pub currency_imbalances: Vec<CurrencyEquationImbalance>,
    pub is_healthy: bool,
}

#[derive(Debug, FromRow)]
struct TxSumRow {
    ledger_transaction_id: i64,
    currency: String,
    total_debits: i64,
    total_credits: i64,
    entry_count: i64,
}

#[derive(Debug, FromRow)]
struct AccountEntrySumRow {
    ledger_account_id: i64,
    total_debits: i64,
    total_credits: i64,
}

pub async fn reconcile_all() -> laravel::Result<ReconciliationReport> {
    let unbalanced_rows = db::query!(
        "SELECT
            ledger_transaction_id,
            currency,
            COALESCE(SUM(CASE WHEN direction = 'debit' THEN amount_minor ELSE 0 END), 0)::BIGINT AS total_debits,
            COALESCE(SUM(CASE WHEN direction = 'credit' THEN amount_minor ELSE 0 END), 0)::BIGINT AS total_credits,
            COUNT(*)::BIGINT AS entry_count
         FROM ledger_entries
         GROUP BY ledger_transaction_id, currency
         HAVING
            COALESCE(SUM(CASE WHEN direction = 'debit' THEN amount_minor ELSE 0 END), 0)
            <> COALESCE(SUM(CASE WHEN direction = 'credit' THEN amount_minor ELSE 0 END), 0)
            OR COUNT(*) < 2"
    )
    .select_as::<TxSumRow>()
    .await?;

    let unbalanced_transactions: Vec<UnbalancedTransactionIssue> = unbalanced_rows
        .into_iter()
        .map(|row| UnbalancedTransactionIssue {
            ledger_transaction_id: row.ledger_transaction_id,
            currency: row.currency,
            total_debits: row.total_debits,
            total_credits: row.total_credits,
            entry_count: row.entry_count,
        })
        .collect();

    let entry_sums = db::query!(
        "SELECT
            ledger_account_id,
            COALESCE(SUM(CASE WHEN direction = 'debit' THEN amount_minor ELSE 0 END), 0)::BIGINT AS total_debits,
            COALESCE(SUM(CASE WHEN direction = 'credit' THEN amount_minor ELSE 0 END), 0)::BIGINT AS total_credits
         FROM ledger_entries
         GROUP BY ledger_account_id"
    )
    .select_as::<AccountEntrySumRow>()
    .await?;

    let sum_map: BTreeMap<i64, (i64, i64)> = entry_sums
        .into_iter()
        .map(|r| (r.ledger_account_id, (r.total_debits, r.total_credits)))
        .collect();

    let accounts = LedgerAccount::query().order_by(LedgerAccount::id).get().await?;
    let accounts_checked = accounts.len();

    let mut account_mismatches = Vec::new();
    let mut currency_totals: BTreeMap<String, (i64, i64)> = BTreeMap::new();

    for acct in accounts {
        let (debits, credits) = sum_map.get(&acct.id).copied().unwrap_or((0, 0));
        let expected = match acct.account_type.normal_side() {
            EntryDirection::Debit => debits.checked_sub(credits).ok_or(DomainError::ArithmeticOverflow)?,
            EntryDirection::Credit => credits.checked_sub(debits).ok_or(DomainError::ArithmeticOverflow)?,
        };

        if acct.balance_minor != expected || (acct.balance_minor < 0 && !acct.account_type.allows_negative_balance()) {
            account_mismatches.push(AccountBalanceMismatch {
                account_id: acct.id,
                currency: acct.currency.clone(),
                stored_balance_minor: acct.balance_minor,
                expected_balance_minor: expected,
            });
        }

        let bucket = currency_totals.entry(acct.currency).or_insert((0, 0));
        match acct.account_type.normal_side() {
            EntryDirection::Credit => {
                bucket.0 = bucket
                    .0
                    .checked_add(acct.balance_minor)
                    .ok_or(DomainError::ArithmeticOverflow)?;
            }
            EntryDirection::Debit => {
                bucket.1 = bucket
                    .1
                    .checked_add(acct.balance_minor)
                    .ok_or(DomainError::ArithmeticOverflow)?;
            }
        }
    }

    let currency_imbalances: Vec<CurrencyEquationImbalance> = currency_totals
        .into_iter()
        .filter(|(_, (credit_total, debit_total))| credit_total != debit_total)
        .map(|(currency, (credit_total, debit_total))| CurrencyEquationImbalance {
            currency,
            credit_normal_total_minor: credit_total,
            debit_normal_total_minor: debit_total,
        })
        .collect();

    let is_healthy =
        unbalanced_transactions.is_empty() && account_mismatches.is_empty() && currency_imbalances.is_empty();

    Ok(ReconciliationReport {
        checked_at: laravel::now().timestamp(),
        accounts_checked,
        unbalanced_transactions,
        account_mismatches,
        currency_imbalances,
        is_healthy,
    })
}
