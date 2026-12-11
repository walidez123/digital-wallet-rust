use laravel::db;
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::modules::admin::settings::{self, WalletSettingsSnapshot};
use crate::modules::identity::actions::{self, RequestContext};
use crate::modules::identity::models::User;
use crate::modules::ledger::engine::{self, PostTransactionRequest, PostingLeg};
use crate::modules::ledger::fx;
use crate::modules::ledger::models::{AccountType, EntryDirection, LedgerTransactionKind};
use crate::modules::wallet::limits;
use crate::modules::wallet::models::{UserBankAccount, WithdrawalRequest, WithdrawalStatus};
use crate::shared::audit::{self, AuditRecord};
use crate::shared::{DomainError, Money};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BankDetailsInput {
    pub bank_name: String,
    pub account_holder_name: String,
    pub account_number: String,
    pub iban: Option<String>,
}

pub async fn list_bank_accounts(user_id: i64) -> laravel::Result<Vec<UserBankAccount>> {
    UserBankAccount::query()
        .filter(UserBankAccount::user_id.eq(user_id))
        .order_by(UserBankAccount::is_default.desc())
        .order_by(UserBankAccount::id.desc())
        .get()
        .await
}

pub async fn create_bank_account(
    user: &User,
    bank_name: String,
    account_holder_name: String,
    account_number: String,
    iban: Option<String>,
    currency: String,
    is_default: bool,
) -> laravel::Result<UserBankAccount> {
    let cur = fx::get_active_currency(&currency).await?.code;
    let clean_bank = bank_name.trim().to_owned();
    let clean_holder = account_holder_name.trim().to_owned();
    let clean_acct = account_number.trim().to_owned();
    let clean_iban = iban.map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty());

    let user_id = user.id;

    db::transaction(async move |_| {
        if is_default {
            update!(UserBankAccount::query().filter(UserBankAccount::user_id.eq(user_id)) {
                is_default: false,
            })
            .await?;
        }

        create!(UserBankAccount {
            user_id: user_id,
            bank_name: &clean_bank,
            account_holder_name: &clean_holder,
            account_number: &clean_acct,
            iban: clean_iban.clone(),
            currency: &cur,
            is_default: is_default,
        })
        .await
    })
    .await
}

pub async fn delete_bank_account(user: &User, bank_account_id: i64) -> laravel::Result<()> {
    let account = UserBankAccount::find_or_fail(bank_account_id).await?;
    if account.user_id != user.id {
        return Err(laravel::abort(403));
    }
    account.delete().await?;
    Ok(())
}

pub async fn compute_withdrawal_fee(
    amount_minor: i64,
    currency: &str,
    settings: &WalletSettingsSnapshot,
) -> laravel::Result<i64> {
    let cur = fx::get_active_currency(currency).await?;
    let base = fx::base_currency().await?;

    let fixed_in_currency = if settings.withdrawal_fixed_fee_minor == 0 || cur.code == base.code {
        settings.withdrawal_fixed_fee_minor
    } else {
        let (rate, _) = fx::resolve_rate(&base.code, &cur.code).await?;
        fx::convert_minor_exact(
            settings.withdrawal_fixed_fee_minor,
            &rate,
            base.minor_unit_digits,
            cur.minor_unit_digits,
        )?
    };

    let fee =
        Money::from_minor(amount_minor).fee_from_bps(fixed_in_currency, settings.withdrawal_fee_bps, None, None)?;

    Ok(fee.minor())
}

fn verify_withdrawal_idempotency(existing: &WithdrawalRequest, user_id: i64) -> Result<(), DomainError> {
    if existing.user_id == user_id {
        Ok(())
    } else {
        Err(DomainError::DuplicateRequest)
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn request_withdrawal(
    user: &mut User,
    amount_minor: i64,
    bank_account_id: Option<i64>,
    inline_bank: Option<BankDetailsInput>,
    pin: &str,
    idempotency_key: String,
    ctx: RequestContext,
) -> laravel::Result<WithdrawalRequest> {
    if amount_minor <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Withdrawal amount must be greater than zero.".to_owned(),
        }
        .into());
    }

    let idem_key = idempotency_key.trim().to_owned();
    if idem_key.is_empty() {
        return Err(DomainError::DuplicateRequest.into());
    }

    if let Some(existing) = WithdrawalRequest::query()
        .filter(WithdrawalRequest::idempotency_key.eq(&idem_key))
        .first()
        .await?
    {
        verify_withdrawal_idempotency(&existing, user.id)?;
        return Ok(existing);
    }

    actions::verify_pin(user, pin).await?;

    let resolved_bank = if let Some(saved_id) = bank_account_id {
        let saved = UserBankAccount::find_or_fail(saved_id).await?;
        if saved.user_id != user.id {
            return Err(laravel::abort(403));
        }
        if saved.currency != user.default_currency {
            return Err(DomainError::CurrencyUnsupported { code: saved.currency }.into());
        }
        BankDetailsInput {
            bank_name: saved.bank_name,
            account_holder_name: saved.account_holder_name,
            account_number: saved.account_number,
            iban: saved.iban,
        }
    } else if let Some(inline) = inline_bank {
        let bank_name = inline.bank_name.trim().to_owned();
        let holder = inline.account_holder_name.trim().to_owned();
        let acct = inline.account_number.trim().to_owned();
        if bank_name.is_empty() || holder.is_empty() || acct.is_empty() {
            return Err(DomainError::InvalidStateTransition {
                message: "Bank name, account holder, and account number are required.".to_owned(),
            }
            .into());
        }
        BankDetailsInput {
            bank_name,
            account_holder_name: holder,
            account_number: acct,
            iban: inline.iban.map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()),
        }
    } else {
        return Err(DomainError::InvalidStateTransition {
            message: "Provide either bank_account_id or inline bank details.".to_owned(),
        }
        .into());
    };

    let currency = user.default_currency.clone();
    let settings = settings::get_settings().await?;
    let fee_minor = compute_withdrawal_fee(amount_minor, &currency, &settings).await?;
    let total_hold_minor = amount_minor
        .checked_add(fee_minor)
        .ok_or(DomainError::ArithmeticOverflow)?;
    let base_amount_usd_minor = fx::normalize_to_base_minor(amount_minor, &currency).await?;

    engine::ensure_user_main_wallet(user.id, &currency).await?;
    let main_wallet = engine::get_user_main_wallet(user.id, &currency).await?;
    let hold_wallet = engine::get_user_withdrawal_hold(user.id, &currency).await?;

    let user_snapshot = user.clone();
    let idem_clone = idem_key.clone();
    let bank_clone = resolved_bank;
    let cur_clone = currency.clone();
    let main_wallet_id = main_wallet.id;
    let hold_wallet_id = hold_wallet.id;

    let result = db::transaction_with_attempts(3, async move |_| {
        if let Some(existing) = WithdrawalRequest::query()
            .filter(WithdrawalRequest::idempotency_key.eq(&idem_clone))
            .first()
            .await?
        {
            verify_withdrawal_idempotency(&existing, user_snapshot.id)?;
            return Ok(existing);
        }

        let _: i64 = db::query!("SELECT id FROM ledger_accounts WHERE id = {main_wallet_id} FOR UPDATE")
            .select_as::<i64>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| DomainError::InvalidStateTransition {
                message: "Main wallet ledger account missing.".to_owned(),
            })?;

        limits::check_outgoing_limit(&user_snapshot, base_amount_usd_minor, &settings).await?;

        let post_req = PostTransactionRequest {
            idempotency_key: format!("withdrawal:{idem_clone}:hold"),
            kind: LedgerTransactionKind::WithdrawalHold,
            reference_type: Some("withdrawal_request".to_owned()),
            reference_id: None,
            description: Some(format!("Withdrawal hold ({})", bank_clone.bank_name)),
            metadata_json: Some(json!({
                "user_id": user_snapshot.id,
                "amount_minor": amount_minor,
                "fee_minor": fee_minor,
            })),
            created_by_user_id: Some(user_snapshot.id),
            legs: vec![
                PostingLeg {
                    account_id: main_wallet_id,
                    direction: EntryDirection::Debit,
                    amount_minor: total_hold_minor,
                    currency: cur_clone.clone(),
                },
                PostingLeg {
                    account_id: hold_wallet_id,
                    direction: EntryDirection::Credit,
                    amount_minor: total_hold_minor,
                    currency: cur_clone.clone(),
                },
            ],
        };

        let hold_tx = engine::post_transaction_in_tx(&post_req).await?;

        let withdrawal = create!(WithdrawalRequest {
            idempotency_key: &idem_clone,
            user_id: user_snapshot.id,
            currency: &cur_clone,
            amount_minor: amount_minor,
            fee_minor: fee_minor,
            total_hold_minor: total_hold_minor,
            base_amount_usd_minor: base_amount_usd_minor,
            bank_name: &bank_clone.bank_name,
            account_holder_name: &bank_clone.account_holder_name,
            account_number: &bank_clone.account_number,
            iban: bank_clone.iban.clone(),
            status: WithdrawalStatus::Pending,
            hold_ledger_transaction_id: hold_tx.id,
        })
        .await?;

        Ok(withdrawal)
    })
    .await;

    let withdrawal = match result {
        Ok(w) => w,
        Err(err) if db::is_unique_violation(&err) => {
            if let Some(existing) = WithdrawalRequest::query()
                .filter(WithdrawalRequest::idempotency_key.eq(&idem_key))
                .first()
                .await?
            {
                verify_withdrawal_idempotency(&existing, user.id)?;
                return Ok(existing);
            }
            return Err(err);
        }
        Err(err) => return Err(err),
    };

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "wallet.withdrawal.requested".to_owned(),
        target_type: Some("withdrawal_request".to_owned()),
        target_id: Some(withdrawal.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "amount_minor": withdrawal.amount_minor,
            "fee_minor": withdrawal.fee_minor,
            "total_hold_minor": withdrawal.total_hold_minor,
            "currency": withdrawal.currency,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(withdrawal)
}

pub async fn cancel_withdrawal(
    user: &User,
    withdrawal_id: i64,
    ctx: RequestContext,
) -> laravel::Result<WithdrawalRequest> {
    let user_id = user.id;

    let cancelled = db::transaction_with_attempts(3, async move |_| {
        let mut req = db::query!("SELECT * FROM withdrawal_requests WHERE id = {withdrawal_id} FOR UPDATE")
            .select_as::<WithdrawalRequest>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if req.user_id != user_id {
            return Err(laravel::abort(403));
        }

        if req.status != WithdrawalStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Only pending withdrawal requests can be cancelled.".to_owned(),
            }
            .into());
        }

        let main_wallet = engine::get_user_main_wallet(req.user_id, &req.currency).await?;
        let hold_wallet = engine::get_user_withdrawal_hold(req.user_id, &req.currency).await?;

        let post_req = PostTransactionRequest {
            idempotency_key: format!("withdrawal:{withdrawal_id}:cancel"),
            kind: LedgerTransactionKind::WithdrawalRelease,
            reference_type: Some("withdrawal_request".to_owned()),
            reference_id: Some(req.id),
            description: Some("Withdrawal cancelled by user".to_owned()),
            metadata_json: None,
            created_by_user_id: Some(user_id),
            legs: vec![
                PostingLeg {
                    account_id: hold_wallet.id,
                    direction: EntryDirection::Debit,
                    amount_minor: req.total_hold_minor,
                    currency: req.currency.clone(),
                },
                PostingLeg {
                    account_id: main_wallet.id,
                    direction: EntryDirection::Credit,
                    amount_minor: req.total_hold_minor,
                    currency: req.currency.clone(),
                },
            ],
        };

        let release_tx = engine::post_transaction_in_tx(&post_req).await?;

        update!(req {
            status: WithdrawalStatus::Cancelled,
            release_ledger_transaction_id: Some(release_tx.id),
        })
        .await?;

        Ok(req)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "wallet.withdrawal.cancelled".to_owned(),
        target_type: Some("withdrawal_request".to_owned()),
        target_id: Some(cancelled.id.to_string()),
        before_json: Some(json!({ "status": "pending" })),
        after_json: Some(json!({ "status": "cancelled" })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(cancelled)
}

pub async fn complete_withdrawal(
    admin: &User,
    withdrawal_id: i64,
    bank_reference: String,
    ctx: RequestContext,
) -> laravel::Result<WithdrawalRequest> {
    let admin_id = admin.id;
    let clean_ref = bank_reference.trim().to_owned();

    let completed = db::transaction_with_attempts(3, async move |_| {
        let mut req = db::query!("SELECT * FROM withdrawal_requests WHERE id = {withdrawal_id} FOR UPDATE")
            .select_as::<WithdrawalRequest>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if req.status != WithdrawalStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Only pending withdrawal requests can be completed.".to_owned(),
            }
            .into());
        }

        let hold_wallet = engine::get_user_withdrawal_hold(req.user_id, &req.currency).await?;
        let withdrawal_clearing =
            engine::get_system_account(AccountType::SystemWithdrawalClearing, &req.currency).await?;
        let fee_revenue = engine::get_system_account(AccountType::SystemFeeRevenue, &req.currency).await?;

        let mut legs = vec![
            PostingLeg {
                account_id: hold_wallet.id,
                direction: EntryDirection::Debit,
                amount_minor: req.total_hold_minor,
                currency: req.currency.clone(),
            },
            PostingLeg {
                account_id: withdrawal_clearing.id,
                direction: EntryDirection::Credit,
                amount_minor: req.amount_minor,
                currency: req.currency.clone(),
            },
        ];

        if req.fee_minor > 0 {
            legs.push(PostingLeg {
                account_id: fee_revenue.id,
                direction: EntryDirection::Credit,
                amount_minor: req.fee_minor,
                currency: req.currency.clone(),
            });
        }

        let post_req = PostTransactionRequest {
            idempotency_key: format!("withdrawal:{withdrawal_id}:complete"),
            kind: LedgerTransactionKind::WithdrawalComplete,
            reference_type: Some("withdrawal_request".to_owned()),
            reference_id: Some(req.id),
            description: Some(format!("Withdrawal settled ({clean_ref})")),
            metadata_json: Some(json!({
                "withdrawal_id": req.id,
                "bank_reference": clean_ref,
                "reviewed_by_user_id": admin_id,
            })),
            created_by_user_id: Some(admin_id),
            legs,
        };

        let settlement_tx = engine::post_transaction_in_tx(&post_req).await?;
        let now = laravel::now().timestamp();

        update!(req {
            status: WithdrawalStatus::Completed,
            bank_reference: Some(clean_ref.clone()),
            reviewed_by_user_id: Some(admin_id),
            reviewed_at: Some(now),
            settlement_ledger_transaction_id: Some(settlement_tx.id),
        })
        .await?;

        Ok(req)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(admin.id),
        action: "admin.withdrawal.completed".to_owned(),
        target_type: Some("withdrawal_request".to_owned()),
        target_id: Some(completed.id.to_string()),
        before_json: Some(json!({ "status": "pending" })),
        after_json: Some(json!({
            "status": "completed",
            "bank_reference": completed.bank_reference,
            "settlement_ledger_transaction_id": completed.settlement_ledger_transaction_id,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    crate::modules::notifications::service::notify_best_effort(crate::modules::notifications::service::NotifyPayload {
        user_id: completed.user_id,
        kind: "withdrawal_completed",
        title: "Withdrawal Completed".to_owned(),
        body: format!(
            "Your withdrawal of {} {} has been settled (ref {}).",
            completed.amount_minor,
            completed.currency,
            completed.bank_reference.as_deref().unwrap_or("N/A")
        ),
        data: Some(json!({
            "withdrawal_id": completed.id,
            "amount_minor": completed.amount_minor,
            "currency": completed.currency,
            "bank_reference": completed.bank_reference,
        })),
        send_email: true,
    })
    .await;

    Ok(completed)
}

pub async fn reject_withdrawal(
    admin: &User,
    withdrawal_id: i64,
    reason: String,
    ctx: RequestContext,
) -> laravel::Result<WithdrawalRequest> {
    let admin_id = admin.id;
    let clean_reason = reason.trim().to_owned();

    let rejected = db::transaction_with_attempts(3, async move |_| {
        let mut req = db::query!("SELECT * FROM withdrawal_requests WHERE id = {withdrawal_id} FOR UPDATE")
            .select_as::<WithdrawalRequest>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if req.status != WithdrawalStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Only pending withdrawal requests can be rejected.".to_owned(),
            }
            .into());
        }

        let main_wallet = engine::get_user_main_wallet(req.user_id, &req.currency).await?;
        let hold_wallet = engine::get_user_withdrawal_hold(req.user_id, &req.currency).await?;

        let post_req = PostTransactionRequest {
            idempotency_key: format!("withdrawal:{withdrawal_id}:reject"),
            kind: LedgerTransactionKind::WithdrawalRelease,
            reference_type: Some("withdrawal_request".to_owned()),
            reference_id: Some(req.id),
            description: Some(format!("Withdrawal rejected: {clean_reason}")),
            metadata_json: Some(json!({
                "withdrawal_id": req.id,
                "rejected_by_user_id": admin_id,
            })),
            created_by_user_id: Some(admin_id),
            legs: vec![
                PostingLeg {
                    account_id: hold_wallet.id,
                    direction: EntryDirection::Debit,
                    amount_minor: req.total_hold_minor,
                    currency: req.currency.clone(),
                },
                PostingLeg {
                    account_id: main_wallet.id,
                    direction: EntryDirection::Credit,
                    amount_minor: req.total_hold_minor,
                    currency: req.currency.clone(),
                },
            ],
        };

        let release_tx = engine::post_transaction_in_tx(&post_req).await?;
        let now = laravel::now().timestamp();

        update!(req {
            status: WithdrawalStatus::Rejected,
            rejection_reason: Some(clean_reason.clone()),
            reviewed_by_user_id: Some(admin_id),
            reviewed_at: Some(now),
            release_ledger_transaction_id: Some(release_tx.id),
        })
        .await?;

        Ok(req)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(admin.id),
        action: "admin.withdrawal.rejected".to_owned(),
        target_type: Some("withdrawal_request".to_owned()),
        target_id: Some(rejected.id.to_string()),
        before_json: Some(json!({ "status": "pending" })),
        after_json: Some(json!({
            "status": "rejected",
            "rejection_reason": rejected.rejection_reason,
            "release_ledger_transaction_id": rejected.release_ledger_transaction_id,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    crate::modules::notifications::service::notify_best_effort(crate::modules::notifications::service::NotifyPayload {
        user_id: rejected.user_id,
        kind: "withdrawal_rejected",
        title: "Withdrawal Rejected".to_owned(),
        body: format!(
            "Your withdrawal of {} {} was rejected and funds returned: {}",
            rejected.amount_minor,
            rejected.currency,
            rejected.rejection_reason.as_deref().unwrap_or("No reason provided")
        ),
        data: Some(json!({
            "withdrawal_id": rejected.id,
            "reason": rejected.rejection_reason,
        })),
        send_email: true,
    })
    .await;

    Ok(rejected)
}
