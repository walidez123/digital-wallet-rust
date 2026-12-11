use std::collections::{BTreeMap, BTreeSet};

use laravel::db;
use laravel::model::create;
use serde_json::Value;

use crate::modules::ledger::fx;
use crate::modules::ledger::models::{
    AccountStatus, AccountType, EntryDirection, LedgerAccount, LedgerEntry, LedgerTransaction, LedgerTransactionKind,
};
use crate::shared::DomainError;

#[derive(Clone, Debug)]
pub struct PostingLeg {
    pub account_id: i64,
    pub direction: EntryDirection,
    pub amount_minor: i64,
    pub currency: String,
}

#[derive(Clone, Debug)]
pub struct PostTransactionRequest {
    pub idempotency_key: String,
    pub kind: LedgerTransactionKind,
    pub reference_type: Option<String>,
    pub reference_id: Option<i64>,
    pub description: Option<String>,
    pub metadata_json: Option<Value>,
    pub created_by_user_id: Option<i64>,
    pub legs: Vec<PostingLeg>,
}

pub async fn ensure_system_accounts(currency: &str) -> laravel::Result<Vec<LedgerAccount>> {
    let cur = fx::get_active_currency(currency).await?;
    let code = &cur.code;
    let status = AccountStatus::Active;

    for acct_type in AccountType::SYSTEM_TYPES {
        let name = acct_type.default_name();
        db::query!(
            "INSERT INTO ledger_accounts (
                account_type, user_id, currency, name, status, balance_minor, created_at, updated_at
             ) VALUES (
                {acct_type}, NULL, {code}, {name}, {status}, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP
             )
             ON CONFLICT DO NOTHING"
        )
        .statement()
        .await?;
    }

    LedgerAccount::query()
        .filter(LedgerAccount::user_id.is_null() & LedgerAccount::currency.eq(code))
        .get()
        .await
}

pub async fn get_system_account(account_type: AccountType, currency: &str) -> laravel::Result<LedgerAccount> {
    if !account_type.is_system() {
        return Err(DomainError::InvalidStateTransition {
            message: "Requested account type is not a system account.".to_string(),
        }
        .into());
    }

    let cur = fx::get_active_currency(currency).await?;

    if let Some(existing) = LedgerAccount::query()
        .filter(
            LedgerAccount::user_id.is_null()
                & LedgerAccount::account_type.eq(account_type)
                & LedgerAccount::currency.eq(&cur.code),
        )
        .first()
        .await?
    {
        return Ok(existing);
    }

    ensure_system_accounts(&cur.code).await?;

    LedgerAccount::query()
        .filter(
            LedgerAccount::user_id.is_null()
                & LedgerAccount::account_type.eq(account_type)
                & LedgerAccount::currency.eq(&cur.code),
        )
        .first()
        .await?
        .ok_or_else(|| {
            DomainError::InvalidStateTransition {
                message: format!("Failed to provision system account for {}", cur.code),
            }
            .into()
        })
}

pub async fn provision_user_core_accounts(
    user_id: i64,
    currency: &str,
) -> laravel::Result<(LedgerAccount, LedgerAccount)> {
    let cur = fx::get_active_currency(currency).await?;
    ensure_system_accounts(&cur.code).await?;

    let code = &cur.code;
    let status = AccountStatus::Active;

    for acct_type in [AccountType::UserMain, AccountType::UserWithdrawalHold] {
        let name = acct_type.default_name();
        db::query!(
            "INSERT INTO ledger_accounts (
                account_type, user_id, currency, name, status, balance_minor, created_at, updated_at
             ) VALUES (
                {acct_type}, {user_id}, {code}, {name}, {status}, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP
             )
             ON CONFLICT DO NOTHING"
        )
        .statement()
        .await?;
    }

    let main_wallet = get_user_core_account(user_id, AccountType::UserMain, code).await?;
    let withdrawal_hold = get_user_core_account(user_id, AccountType::UserWithdrawalHold, code).await?;

    Ok((main_wallet, withdrawal_hold))
}

async fn get_user_core_account(
    user_id: i64,
    account_type: AccountType,
    currency: &str,
) -> laravel::Result<LedgerAccount> {
    let code = currency.trim().to_uppercase();
    LedgerAccount::query()
        .filter(
            LedgerAccount::user_id.eq(user_id)
                & LedgerAccount::account_type.eq(account_type)
                & LedgerAccount::currency.eq(&code),
        )
        .first()
        .await?
        .ok_or_else(|| {
            DomainError::InvalidStateTransition {
                message: format!("Missing core ledger account for user {user_id} ({code})."),
            }
            .into()
        })
}

pub async fn get_user_main_wallet(user_id: i64, currency: &str) -> laravel::Result<LedgerAccount> {
    get_user_core_account(user_id, AccountType::UserMain, currency).await
}

pub async fn ensure_user_main_wallet(user_id: i64, currency: &str) -> laravel::Result<LedgerAccount> {
    let code = currency.trim().to_uppercase();
    if let Some(existing) = LedgerAccount::query()
        .filter(
            LedgerAccount::user_id.eq(user_id)
                & LedgerAccount::account_type.eq(AccountType::UserMain)
                & LedgerAccount::currency.eq(&code),
        )
        .first()
        .await?
    {
        return Ok(existing);
    }

    let (main_wallet, _) = provision_user_core_accounts(user_id, &code).await?;
    Ok(main_wallet)
}

pub async fn get_user_withdrawal_hold(user_id: i64, currency: &str) -> laravel::Result<LedgerAccount> {
    get_user_core_account(user_id, AccountType::UserWithdrawalHold, currency).await
}

pub async fn create_user_savings_account(user_id: i64, currency: &str, name: &str) -> laravel::Result<LedgerAccount> {
    let cur = fx::get_active_currency(currency).await?;
    ensure_system_accounts(&cur.code).await?;

    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(DomainError::InvalidStateTransition {
            message: "Savings account name cannot be empty.".to_string(),
        }
        .into());
    }

    create!(LedgerAccount {
        account_type: AccountType::UserSavings,
        user_id: Some(user_id),
        currency: &cur.code,
        name: Some(clean_name),
        status: AccountStatus::Active,
        balance_minor: 0,
    })
    .await
}

pub async fn total_user_balance_minor(user_id: i64) -> laravel::Result<i64> {
    let accounts = LedgerAccount::query()
        .filter(LedgerAccount::user_id.eq(user_id))
        .get()
        .await?;

    let mut total: i64 = 0;
    for acct in accounts {
        total = total
            .checked_add(acct.balance_minor)
            .ok_or(DomainError::ArithmeticOverflow)?;
    }

    Ok(total)
}

fn validate_post_request(req: &PostTransactionRequest) -> Result<(), DomainError> {
    if req.idempotency_key.trim().is_empty() || req.legs.len() < 2 {
        return Err(DomainError::UnbalancedLedger);
    }

    let mut totals_by_currency: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for leg in &req.legs {
        if leg.amount_minor <= 0 {
            return Err(DomainError::UnbalancedLedger);
        }
        let currency = leg.currency.trim().to_uppercase();
        if !crate::shared::is_valid_currency_code(&currency) {
            return Err(DomainError::CurrencyUnsupported { code: currency });
        }

        let entry = totals_by_currency.entry(currency).or_insert((0, 0));
        match leg.direction {
            EntryDirection::Debit => {
                entry.0 = entry
                    .0
                    .checked_add(leg.amount_minor)
                    .ok_or(DomainError::ArithmeticOverflow)?;
            }
            EntryDirection::Credit => {
                entry.1 = entry
                    .1
                    .checked_add(leg.amount_minor)
                    .ok_or(DomainError::ArithmeticOverflow)?;
            }
        }
    }

    if totals_by_currency.is_empty() {
        return Err(DomainError::UnbalancedLedger);
    }

    for (_, (debits, credits)) in totals_by_currency {
        if debits <= 0 || debits != credits {
            return Err(DomainError::UnbalancedLedger);
        }
    }

    Ok(())
}

fn verify_idempotent_match(existing: &LedgerTransaction, req: &PostTransactionRequest) -> Result<(), DomainError> {
    if existing.kind == req.kind
        && existing.reference_type == req.reference_type
        && existing.reference_id == req.reference_id
    {
        Ok(())
    } else {
        Err(DomainError::DuplicateRequest)
    }
}

/// Executes a double-entry ledger posting inside an active database transaction.
/// Callers invoking this from an outer `db::transaction` / `db::transaction_with_attempts`
/// handle any outer unique-violation idempotency replay themselves.
pub async fn post_transaction_in_tx(req: &PostTransactionRequest) -> laravel::Result<LedgerTransaction> {
    validate_post_request(req)?;

    let key = req.idempotency_key.trim().to_string();
    if let Some(existing) = LedgerTransaction::query()
        .filter(LedgerTransaction::idempotency_key.eq(&key))
        .first()
        .await?
    {
        verify_idempotent_match(&existing, req)?;
        return Ok(existing);
    }

    let sorted_ids: Vec<i64> = req
        .legs
        .iter()
        .map(|leg| leg.account_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let locked = db::query!("SELECT * FROM ledger_accounts WHERE id IN ({...sorted_ids}) ORDER BY id ASC FOR UPDATE")
        .select_as::<LedgerAccount>()
        .await?;

    if locked.len() != sorted_ids.len() {
        return Err(DomainError::InvalidStateTransition {
            message: "One or more referenced ledger accounts do not exist.".to_string(),
        }
        .into());
    }

    let mut account_map: BTreeMap<i64, LedgerAccount> = locked.into_iter().map(|acct| (acct.id, acct)).collect();

    let ledger_tx = create!(LedgerTransaction {
        idempotency_key: &key,
        kind: req.kind,
        reference_type: req.reference_type.clone(),
        reference_id: req.reference_id,
        description: req.description.clone(),
        metadata_json: req.metadata_json.clone(),
        created_by_user_id: req.created_by_user_id,
    })
    .await?;

    let mut modified_ids: BTreeSet<i64> = BTreeSet::new();

    for leg in &req.legs {
        let currency = leg.currency.trim().to_uppercase();
        let acct = account_map
            .get_mut(&leg.account_id)
            .ok_or_else(|| DomainError::InvalidStateTransition {
                message: "Ledger account missing from lock set.".to_string(),
            })?;

        if acct.status != AccountStatus::Active {
            return Err(DomainError::InvalidStateTransition {
                message: format!("Ledger account {} is closed.", acct.id),
            }
            .into());
        }

        if acct.currency != currency {
            return Err(DomainError::CurrencyUnsupported { code: currency }.into());
        }

        let next_balance = if leg.direction == acct.account_type.normal_side() {
            acct.balance_minor
                .checked_add(leg.amount_minor)
                .ok_or(DomainError::ArithmeticOverflow)?
        } else {
            acct.balance_minor
                .checked_sub(leg.amount_minor)
                .ok_or(DomainError::ArithmeticOverflow)?
        };

        if next_balance < 0 && !acct.account_type.allows_negative_balance() {
            return Err(DomainError::InsufficientFunds.into());
        }

        acct.balance_minor = next_balance;
        modified_ids.insert(acct.id);

        create!(LedgerEntry {
            ledger_transaction_id: ledger_tx.id,
            ledger_account_id: acct.id,
            direction: leg.direction,
            amount_minor: leg.amount_minor,
            currency: &currency,
            balance_after_minor: next_balance,
        })
        .await?;
    }

    for acct_id in modified_ids {
        if let Some(acct) = account_map.get(&acct_id) {
            let final_balance = acct.balance_minor;
            db::query!(
                "UPDATE ledger_accounts
                 SET balance_minor = {final_balance}, updated_at = CURRENT_TIMESTAMP
                 WHERE id = {acct_id}"
            )
            .statement()
            .await?;
        }
    }

    Ok(ledger_tx)
}

pub async fn post_transaction(req: PostTransactionRequest) -> laravel::Result<LedgerTransaction> {
    validate_post_request(&req)?;

    if let Some(existing) = LedgerTransaction::query()
        .filter(LedgerTransaction::idempotency_key.eq(req.idempotency_key.trim()))
        .first()
        .await?
    {
        verify_idempotent_match(&existing, &req)?;
        return Ok(existing);
    }

    let tx_req = req.clone();
    let result = db::transaction_with_attempts(3, async move |_| post_transaction_in_tx(&tx_req).await).await;

    match result {
        Ok(tx) => Ok(tx),
        Err(err) if db::is_unique_violation(&err) => {
            if let Some(existing) = LedgerTransaction::query()
                .filter(LedgerTransaction::idempotency_key.eq(req.idempotency_key.trim()))
                .first()
                .await?
            {
                verify_idempotent_match(&existing, &req)?;
                Ok(existing)
            } else {
                Err(err)
            }
        }
        Err(err) => Err(err),
    }
}
