use laravel::db;
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::json;

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::ledger::engine::{self, PostTransactionRequest, PostingLeg};
use crate::modules::ledger::fx;
use crate::modules::ledger::models::{AccountStatus, EntryDirection, LedgerAccount, LedgerTransactionKind};
use crate::modules::savings::interest;
use crate::modules::savings::models::{SavingsAccount, SavingsAccountStatus, SavingsPlan};
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

#[derive(Clone, Debug, Serialize)]
pub struct SavingsAccountView {
    pub account: SavingsAccount,
    pub balance_minor: i64,
    pub effective_min_balance_minor: i64,
    pub plan: SavingsPlan,
}

async fn hydrate_account_view(account: SavingsAccount) -> laravel::Result<SavingsAccountView> {
    let ledger = LedgerAccount::find_or_fail(account.ledger_account_id).await?;
    let plan = SavingsPlan::find_or_fail(account.savings_plan_id).await?;
    let effective_min_balance_minor = interest::resolve_min_balance_minor(&plan, &account.currency).await?;

    Ok(SavingsAccountView {
        account,
        balance_minor: ledger.balance_minor,
        effective_min_balance_minor,
        plan,
    })
}

pub async fn list_user_accounts(user: &User) -> laravel::Result<Vec<SavingsAccountView>> {
    let accounts = SavingsAccount::query()
        .filter(SavingsAccount::user_id.eq(user.id))
        .order_by(SavingsAccount::id.desc())
        .get()
        .await?;

    let mut views = Vec::with_capacity(accounts.len());
    for acct in accounts {
        views.push(hydrate_account_view(acct).await?);
    }

    Ok(views)
}

pub async fn show_user_account(user: &User, account_id: i64) -> laravel::Result<SavingsAccountView> {
    let account = SavingsAccount::find_or_fail(account_id).await?;
    if account.user_id != user.id {
        return Err(laravel::abort(403));
    }
    hydrate_account_view(account).await
}

pub async fn open_savings_account(
    user: &User,
    savings_plan_id: i64,
    name: String,
    initial_deposit_minor: Option<i64>,
    idempotency_key: Option<String>,
    ctx: RequestContext,
) -> laravel::Result<SavingsAccountView> {
    let clean_name = name.trim().to_owned();
    if clean_name.is_empty() {
        return Err(DomainError::InvalidStateTransition {
            message: "Savings account name cannot be empty.".to_owned(),
        }
        .into());
    }

    if let Some(amt) = initial_deposit_minor
        && amt <= 0
    {
        return Err(DomainError::InvalidStateTransition {
            message: "initial_deposit_minor must be positive when provided.".to_owned(),
        }
        .into());
    }

    let plan = SavingsPlan::find_or_fail(savings_plan_id).await?;
    if !plan.is_active {
        return Err(DomainError::InvalidStateTransition {
            message: "Selected savings plan is not currently active.".to_owned(),
        }
        .into());
    }

    let currency = fx::get_active_currency(&user.default_currency).await?.code;
    let main_wallet = engine::ensure_user_main_wallet(user.id, &currency).await?;
    let user_id = user.id;
    let plan_id = plan.id;
    let freq = plan.payout_frequency;
    let main_wallet_id = main_wallet.id;
    let idem_suffix = idempotency_key.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

    let created = db::transaction_with_attempts(3, async move |_| {
        let savings_ledger = engine::create_user_savings_account(user_id, &currency, &clean_name).await?;

        let now = laravel::now().timestamp();
        let next_payout = interest::next_payout_timestamp(now, freq)?;

        let account = create!(SavingsAccount {
            user_id: user_id,
            savings_plan_id: plan_id,
            ledger_account_id: savings_ledger.id,
            name: &clean_name,
            currency: &currency,
            status: SavingsAccountStatus::Active,
            opened_at: now,
            next_payout_at: next_payout,
        })
        .await?;

        if let Some(deposit_amt) = initial_deposit_minor {
            let idem_key = match &idem_suffix {
                Some(suffix) => format!("savings:{}:open-fund:{suffix}", account.id),
                None => format!("savings:{}:open-fund", account.id),
            };

            let post_req = PostTransactionRequest {
                idempotency_key: idem_key,
                kind: LedgerTransactionKind::SavingsFund,
                reference_type: Some("savings_account".to_owned()),
                reference_id: Some(account.id),
                description: Some(format!("Initial funding for savings vault {}", account.name)),
                metadata_json: Some(json!({ "savings_account_id": account.id })),
                created_by_user_id: Some(user_id),
                legs: vec![
                    PostingLeg {
                        account_id: main_wallet_id,
                        direction: EntryDirection::Debit,
                        amount_minor: deposit_amt,
                        currency: account.currency.clone(),
                    },
                    PostingLeg {
                        account_id: savings_ledger.id,
                        direction: EntryDirection::Credit,
                        amount_minor: deposit_amt,
                        currency: account.currency.clone(),
                    },
                ],
            };
            engine::post_transaction_in_tx(&post_req).await?;
        }

        Ok(account)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "savings.account.opened".to_owned(),
        target_type: Some("savings_account".to_owned()),
        target_id: Some(created.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "name": created.name,
            "savings_plan_id": created.savings_plan_id,
            "currency": created.currency,
            "initial_deposit_minor": initial_deposit_minor,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    hydrate_account_view(created).await
}

pub async fn fund_savings_account(
    user: &User,
    account_id: i64,
    amount_minor: i64,
    idempotency_key: String,
    ctx: RequestContext,
) -> laravel::Result<SavingsAccountView> {
    if amount_minor <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Funding amount must be greater than zero.".to_owned(),
        }
        .into());
    }

    let idem_clean = idempotency_key.trim().to_owned();
    if idem_clean.is_empty() {
        return Err(DomainError::DuplicateRequest.into());
    }

    let user_id = user.id;
    let main_wallet = engine::ensure_user_main_wallet(user_id, &user.default_currency).await?;
    let main_wallet_id = main_wallet.id;

    let account = db::transaction_with_attempts(3, async move |_| {
        let acct = db::query!("SELECT * FROM savings_accounts WHERE id = {account_id} FOR UPDATE")
            .select_as::<SavingsAccount>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if acct.user_id != user_id {
            return Err(laravel::abort(403));
        }

        if acct.status != SavingsAccountStatus::Active {
            return Err(DomainError::InvalidStateTransition {
                message: "Cannot fund a closed savings account.".to_owned(),
            }
            .into());
        }

        let post_req = PostTransactionRequest {
            idempotency_key: format!("savings:{account_id}:fund:{idem_clean}"),
            kind: LedgerTransactionKind::SavingsFund,
            reference_type: Some("savings_account".to_owned()),
            reference_id: Some(acct.id),
            description: Some(format!("Funded savings vault {}", acct.name)),
            metadata_json: Some(json!({ "savings_account_id": acct.id })),
            created_by_user_id: Some(user_id),
            legs: vec![
                PostingLeg {
                    account_id: main_wallet_id,
                    direction: EntryDirection::Debit,
                    amount_minor,
                    currency: acct.currency.clone(),
                },
                PostingLeg {
                    account_id: acct.ledger_account_id,
                    direction: EntryDirection::Credit,
                    amount_minor,
                    currency: acct.currency.clone(),
                },
            ],
        };

        engine::post_transaction_in_tx(&post_req).await?;
        Ok(acct)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "savings.account.funded".to_owned(),
        target_type: Some("savings_account".to_owned()),
        target_id: Some(account.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "amount_minor": amount_minor,
            "currency": account.currency,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    hydrate_account_view(account).await
}

pub async fn withdraw_from_savings_account(
    user: &User,
    account_id: i64,
    amount_minor: i64,
    idempotency_key: String,
    ctx: RequestContext,
) -> laravel::Result<SavingsAccountView> {
    if amount_minor <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Withdrawal amount must be greater than zero.".to_owned(),
        }
        .into());
    }

    let idem_clean = idempotency_key.trim().to_owned();
    if idem_clean.is_empty() {
        return Err(DomainError::DuplicateRequest.into());
    }

    let user_id = user.id;
    let main_wallet = engine::ensure_user_main_wallet(user_id, &user.default_currency).await?;
    let main_wallet_id = main_wallet.id;

    let account = db::transaction_with_attempts(3, async move |_| {
        let acct = db::query!("SELECT * FROM savings_accounts WHERE id = {account_id} FOR UPDATE")
            .select_as::<SavingsAccount>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if acct.user_id != user_id {
            return Err(laravel::abort(403));
        }

        if acct.status != SavingsAccountStatus::Active {
            return Err(DomainError::InvalidStateTransition {
                message: "Cannot withdraw from a closed savings account.".to_owned(),
            }
            .into());
        }

        let post_req = PostTransactionRequest {
            idempotency_key: format!("savings:{account_id}:withdraw:{idem_clean}"),
            kind: LedgerTransactionKind::SavingsWithdraw,
            reference_type: Some("savings_account".to_owned()),
            reference_id: Some(acct.id),
            description: Some(format!("Withdrew from savings vault {}", acct.name)),
            metadata_json: Some(json!({ "savings_account_id": acct.id })),
            created_by_user_id: Some(user_id),
            legs: vec![
                PostingLeg {
                    account_id: acct.ledger_account_id,
                    direction: EntryDirection::Debit,
                    amount_minor,
                    currency: acct.currency.clone(),
                },
                PostingLeg {
                    account_id: main_wallet_id,
                    direction: EntryDirection::Credit,
                    amount_minor,
                    currency: acct.currency.clone(),
                },
            ],
        };

        engine::post_transaction_in_tx(&post_req).await?;
        Ok(acct)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "savings.account.withdrawn".to_owned(),
        target_type: Some("savings_account".to_owned()),
        target_id: Some(account.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "amount_minor": amount_minor,
            "currency": account.currency,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    hydrate_account_view(account).await
}

pub async fn close_savings_account(
    user: &User,
    account_id: i64,
    ctx: RequestContext,
) -> laravel::Result<SavingsAccountView> {
    let user_id = user.id;
    let main_wallet = engine::ensure_user_main_wallet(user_id, &user.default_currency).await?;
    let main_wallet_id = main_wallet.id;

    let (closed_acct, swept_minor) = db::transaction_with_attempts(3, async move |_| {
        let mut acct = db::query!("SELECT * FROM savings_accounts WHERE id = {account_id} FOR UPDATE")
            .select_as::<SavingsAccount>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if acct.user_id != user_id {
            return Err(laravel::abort(403));
        }

        if acct.status != SavingsAccountStatus::Active {
            return Err(DomainError::InvalidStateTransition {
                message: "Savings account is already closed.".to_owned(),
            }
            .into());
        }

        let ledger_id = acct.ledger_account_id;
        let ledger_acct = db::query!("SELECT * FROM ledger_accounts WHERE id = {ledger_id} FOR UPDATE")
            .select_as::<LedgerAccount>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| DomainError::InvalidStateTransition {
                message: "Savings ledger account missing.".to_owned(),
            })?;

        let balance = ledger_acct.balance_minor;
        if balance > 0 {
            let post_req = PostTransactionRequest {
                idempotency_key: format!("savings:{account_id}:close-sweep"),
                kind: LedgerTransactionKind::SavingsWithdraw,
                reference_type: Some("savings_account".to_owned()),
                reference_id: Some(acct.id),
                description: Some(format!("Close sweep for savings vault {}", acct.name)),
                metadata_json: Some(json!({ "savings_account_id": acct.id })),
                created_by_user_id: Some(user_id),
                legs: vec![
                    PostingLeg {
                        account_id: ledger_id,
                        direction: EntryDirection::Debit,
                        amount_minor: balance,
                        currency: acct.currency.clone(),
                    },
                    PostingLeg {
                        account_id: main_wallet_id,
                        direction: EntryDirection::Credit,
                        amount_minor: balance,
                        currency: acct.currency.clone(),
                    },
                ],
            };
            engine::post_transaction_in_tx(&post_req).await?;
        }

        let closed_status = AccountStatus::Closed;
        db::query!(
            "UPDATE ledger_accounts
             SET status = {closed_status}, updated_at = CURRENT_TIMESTAMP
             WHERE id = {ledger_id}"
        )
        .statement()
        .await?;

        let now = laravel::now().timestamp();
        update!(acct {
            status: SavingsAccountStatus::Closed,
            closed_at: Some(now),
        })
        .await?;

        Ok((acct, balance))
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "savings.account.closed".to_owned(),
        target_type: Some("savings_account".to_owned()),
        target_id: Some(closed_acct.id.to_string()),
        before_json: Some(json!({ "status": "active" })),
        after_json: Some(json!({
            "status": "closed",
            "swept_balance_minor": swept_minor,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    hydrate_account_view(closed_acct).await
}
