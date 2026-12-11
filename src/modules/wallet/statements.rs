use laravel::db::{self, FromRow};
use laravel::time::{Dates, Timestamp};
use serde::Serialize;

use crate::modules::admin::settings;
use crate::modules::identity::models::User;
use crate::modules::ledger::models::{
    AccountType, EntryDirection, LedgerAccount, LedgerTransaction, LedgerTransactionKind,
};
use crate::modules::wallet::limits::{self, LimitSnapshot};

#[derive(Clone, Debug, Serialize)]
pub struct WalletSummary {
    pub currency: String,
    pub main_balance_minor: i64,
    pub withdrawal_hold_minor: i64,
    pub savings_total_minor: i64,
    pub limits: LimitSnapshot,
}

#[derive(Clone, Debug, Serialize, FromRow)]
pub struct StatementEntryRow {
    pub entry_id: i64,
    pub ledger_transaction_id: i64,
    pub kind: LedgerTransactionKind,
    pub reference_type: Option<String>,
    pub reference_id: Option<i64>,
    pub description: Option<String>,
    pub ledger_account_id: i64,
    pub account_type: AccountType,
    pub account_name: Option<String>,
    pub direction: EntryDirection,
    pub amount_minor: i64,
    pub currency: String,
    pub balance_after_minor: i64,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, Serialize)]
pub struct TransactionReceipt {
    pub transaction: LedgerTransaction,
    pub entries: Vec<StatementEntryRow>,
}

pub async fn wallet_summary(user: &User) -> laravel::Result<WalletSummary> {
    let accounts = LedgerAccount::query()
        .filter(LedgerAccount::user_id.eq(user.id))
        .get()
        .await?;

    let mut main_balance_minor: i64 = 0;
    let mut withdrawal_hold_minor: i64 = 0;
    let mut savings_total_minor: i64 = 0;

    for acct in accounts {
        match acct.account_type {
            AccountType::UserMain => main_balance_minor += acct.balance_minor,
            AccountType::UserWithdrawalHold => withdrawal_hold_minor += acct.balance_minor,
            AccountType::UserSavings => savings_total_minor += acct.balance_minor,
            _ => {}
        }
    }

    let settings = settings::get_settings().await?;
    let limits = limits::snapshot_for_user(user, &settings).await?;

    Ok(WalletSummary {
        currency: user.default_currency.clone(),
        main_balance_minor,
        withdrawal_hold_minor,
        savings_total_minor,
        limits,
    })
}

pub async fn user_transactions(
    user_id: i64,
    kind_filter: Option<LedgerTransactionKind>,
    limit: i64,
    offset: i64,
) -> laravel::Result<Vec<StatementEntryRow>> {
    let clamped_limit = limit.clamp(1, 100);
    let clamped_offset = offset.max(0);

    match kind_filter {
        Some(kind) => {
            db::query!(
                "SELECT
                    le.id AS entry_id,
                    lt.id AS ledger_transaction_id,
                    lt.kind AS kind,
                    lt.reference_type AS reference_type,
                    lt.reference_id AS reference_id,
                    lt.description AS description,
                    le.ledger_account_id AS ledger_account_id,
                    la.account_type AS account_type,
                    la.name AS account_name,
                    le.direction AS direction,
                    le.amount_minor AS amount_minor,
                    le.currency AS currency,
                    le.balance_after_minor AS balance_after_minor,
                    le.created_at AS created_at
                 FROM ledger_entries le
                 INNER JOIN ledger_accounts la ON la.id = le.ledger_account_id
                 INNER JOIN ledger_transactions lt ON lt.id = le.ledger_transaction_id
                 WHERE la.user_id = {user_id} AND lt.kind = {kind}
                 ORDER BY le.created_at DESC, le.id DESC
                 LIMIT {clamped_limit} OFFSET {clamped_offset}"
            )
            .select_as::<StatementEntryRow>()
            .await
        }
        None => {
            db::query!(
                "SELECT
                    le.id AS entry_id,
                    lt.id AS ledger_transaction_id,
                    lt.kind AS kind,
                    lt.reference_type AS reference_type,
                    lt.reference_id AS reference_id,
                    lt.description AS description,
                    le.ledger_account_id AS ledger_account_id,
                    la.account_type AS account_type,
                    la.name AS account_name,
                    le.direction AS direction,
                    le.amount_minor AS amount_minor,
                    le.currency AS currency,
                    le.balance_after_minor AS balance_after_minor,
                    le.created_at AS created_at
                 FROM ledger_entries le
                 INNER JOIN ledger_accounts la ON la.id = le.ledger_account_id
                 INNER JOIN ledger_transactions lt ON lt.id = le.ledger_transaction_id
                 WHERE la.user_id = {user_id}
                 ORDER BY le.created_at DESC, le.id DESC
                 LIMIT {clamped_limit} OFFSET {clamped_offset}"
            )
            .select_as::<StatementEntryRow>()
            .await
        }
    }
}

pub async fn transaction_receipt(user_id: i64, ledger_transaction_id: i64) -> laravel::Result<TransactionReceipt> {
    let entries = db::query!(
        "SELECT
            le.id AS entry_id,
            lt.id AS ledger_transaction_id,
            lt.kind AS kind,
            lt.reference_type AS reference_type,
            lt.reference_id AS reference_id,
            lt.description AS description,
            le.ledger_account_id AS ledger_account_id,
            la.account_type AS account_type,
            la.name AS account_name,
            le.direction AS direction,
            le.amount_minor AS amount_minor,
            le.currency AS currency,
            le.balance_after_minor AS balance_after_minor,
            le.created_at AS created_at
         FROM ledger_entries le
         INNER JOIN ledger_accounts la ON la.id = le.ledger_account_id
         INNER JOIN ledger_transactions lt ON lt.id = le.ledger_transaction_id
         WHERE la.user_id = {user_id} AND lt.id = {ledger_transaction_id}
         ORDER BY le.id ASC"
    )
    .select_as::<StatementEntryRow>()
    .await?;

    if entries.is_empty() {
        return Err(laravel::abort(404));
    }

    let transaction = LedgerTransaction::find_or_fail(ledger_transaction_id).await?;

    Ok(TransactionReceipt { transaction, entries })
}

pub async fn export_csv_statement(
    user: &User,
    from: Option<Timestamp>,
    to: Option<Timestamp>,
) -> laravel::Result<(String, String)> {
    let uid = user.id;
    let rows = match (from, to) {
        (Some(start), Some(end)) => {
            db::query!(
                "SELECT
                    le.id AS entry_id,
                    lt.id AS ledger_transaction_id,
                    lt.kind AS kind,
                    lt.reference_type AS reference_type,
                    lt.reference_id AS reference_id,
                    lt.description AS description,
                    le.ledger_account_id AS ledger_account_id,
                    la.account_type AS account_type,
                    la.name AS account_name,
                    le.direction AS direction,
                    le.amount_minor AS amount_minor,
                    le.currency AS currency,
                    le.balance_after_minor AS balance_after_minor,
                    le.created_at AS created_at
                 FROM ledger_entries le
                 INNER JOIN ledger_accounts la ON la.id = le.ledger_account_id
                 INNER JOIN ledger_transactions lt ON lt.id = le.ledger_transaction_id
                 WHERE la.user_id = {uid} AND le.created_at >= {start} AND le.created_at <= {end}
                 ORDER BY le.created_at ASC, le.id ASC"
            )
            .select_as::<StatementEntryRow>()
            .await?
        }
        (Some(start), None) => {
            db::query!(
                "SELECT
                    le.id AS entry_id,
                    lt.id AS ledger_transaction_id,
                    lt.kind AS kind,
                    lt.reference_type AS reference_type,
                    lt.reference_id AS reference_id,
                    lt.description AS description,
                    le.ledger_account_id AS ledger_account_id,
                    la.account_type AS account_type,
                    la.name AS account_name,
                    le.direction AS direction,
                    le.amount_minor AS amount_minor,
                    le.currency AS currency,
                    le.balance_after_minor AS balance_after_minor,
                    le.created_at AS created_at
                 FROM ledger_entries le
                 INNER JOIN ledger_accounts la ON la.id = le.ledger_account_id
                 INNER JOIN ledger_transactions lt ON lt.id = le.ledger_transaction_id
                 WHERE la.user_id = {uid} AND le.created_at >= {start}
                 ORDER BY le.created_at ASC, le.id ASC"
            )
            .select_as::<StatementEntryRow>()
            .await?
        }
        (None, Some(end)) => {
            db::query!(
                "SELECT
                    le.id AS entry_id,
                    lt.id AS ledger_transaction_id,
                    lt.kind AS kind,
                    lt.reference_type AS reference_type,
                    lt.reference_id AS reference_id,
                    lt.description AS description,
                    le.ledger_account_id AS ledger_account_id,
                    la.account_type AS account_type,
                    la.name AS account_name,
                    le.direction AS direction,
                    le.amount_minor AS amount_minor,
                    le.currency AS currency,
                    le.balance_after_minor AS balance_after_minor,
                    le.created_at AS created_at
                 FROM ledger_entries le
                 INNER JOIN ledger_accounts la ON la.id = le.ledger_account_id
                 INNER JOIN ledger_transactions lt ON lt.id = le.ledger_transaction_id
                 WHERE la.user_id = {uid} AND le.created_at <= {end}
                 ORDER BY le.created_at ASC, le.id ASC"
            )
            .select_as::<StatementEntryRow>()
            .await?
        }
        (None, None) => {
            db::query!(
                "SELECT
                    le.id AS entry_id,
                    lt.id AS ledger_transaction_id,
                    lt.kind AS kind,
                    lt.reference_type AS reference_type,
                    lt.reference_id AS reference_id,
                    lt.description AS description,
                    le.ledger_account_id AS ledger_account_id,
                    la.account_type AS account_type,
                    la.name AS account_name,
                    le.direction AS direction,
                    le.amount_minor AS amount_minor,
                    le.currency AS currency,
                    le.balance_after_minor AS balance_after_minor,
                    le.created_at AS created_at
                 FROM ledger_entries le
                 INNER JOIN ledger_accounts la ON la.id = le.ledger_account_id
                 INNER JOIN ledger_transactions lt ON lt.id = le.ledger_transaction_id
                 WHERE la.user_id = {uid}
                 ORDER BY le.created_at ASC, le.id ASC"
            )
            .select_as::<StatementEntryRow>()
            .await?
        }
    };

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record([
            "date_utc",
            "transaction_id",
            "kind",
            "account_type",
            "direction",
            "amount_minor",
            "currency",
            "balance_after_minor",
            "description",
        ])
        .map_err(|e| crate::shared::DomainError::InvalidStateTransition {
            message: format!("Failed to encode CSV header: {e}"),
        })?;

    for row in rows {
        let date_str = row.created_at.format("%Y-%m-%dT%H:%M:%SZ");
        let kind_str = serde_json::to_value(row.kind)?.as_str().unwrap_or("unknown").to_owned();
        let acct_str = serde_json::to_value(row.account_type)?
            .as_str()
            .unwrap_or("unknown")
            .to_owned();
        let dir_str = serde_json::to_value(row.direction)?
            .as_str()
            .unwrap_or("unknown")
            .to_owned();

        writer
            .write_record([
                date_str,
                row.ledger_transaction_id.to_string(),
                kind_str,
                acct_str,
                dir_str,
                row.amount_minor.to_string(),
                row.currency,
                row.balance_after_minor.to_string(),
                row.description.unwrap_or_default(),
            ])
            .map_err(|e| crate::shared::DomainError::InvalidStateTransition {
                message: format!("Failed to encode CSV row: {e}"),
            })?;
    }

    let bytes = writer
        .into_inner()
        .map_err(|e| crate::shared::DomainError::InvalidStateTransition {
            message: format!("Failed to finalize CSV output: {e}"),
        })?;
    let csv_text = String::from_utf8(bytes).map_err(|e| crate::shared::DomainError::InvalidStateTransition {
        message: format!("Invalid UTF-8 in CSV export: {e}"),
    })?;

    let filename = format!("statement-{}.csv", user.username);
    Ok((filename, csv_text))
}
