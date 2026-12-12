use laravel::db;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::ledger::engine::{self, PostTransactionRequest, PostingLeg};
use crate::modules::ledger::fx;
use crate::modules::ledger::models::{AccountType, EntryDirection, LedgerTransactionKind};
use crate::modules::wallet::models::{BankDeposit, DepositStatus};
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

pub async fn submit_deposit(
    user: &User,
    amount_minor: i64,
    sender_bank_name: Option<String>,
    sender_account_name: Option<String>,
    transfer_reference: Option<String>,
    receipt: UploadedFile,
    ctx: RequestContext,
) -> laravel::Result<BankDeposit> {
    if amount_minor <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Deposit amount must be greater than zero.".to_owned(),
        }
        .into());
    }

    let currency = fx::get_active_currency(&user.default_currency).await?.code;
    let bytes = receipt.bytes().await?;
    let size_bytes = i64::try_from(receipt.size()).map_err(|_| DomainError::ArithmeticOverflow)?;
    if size_bytes <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Uploaded receipt file is empty.".to_owned(),
        }
        .into());
    }

    let sha256_hex = hex::encode(Sha256::digest(&bytes));
    let mime = receipt.content_type().unwrap_or("application/octet-stream").to_owned();
    let dir = format!("users/{}", user.id);
    let stored_path = receipt.store(&dir).disk("receipts").await?;

    let clean_bank = sender_bank_name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Bank Transfer".to_owned());
    let clean_account = sender_account_name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| user.name.trim().to_owned());
    let clean_ref = transfer_reference
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            format!(
                "DEP-{}-{}",
                laravel::now().timestamp().as_second(),
                sha256_hex[..8].to_uppercase()
            )
        });

    let deposit = create!(BankDeposit {
        user_id: user.id,
        currency: &currency,
        amount_minor: amount_minor,
        sender_bank_name: &clean_bank,
        sender_account_name: &clean_account,
        transfer_reference: &clean_ref,
        receipt_disk: "receipts",
        receipt_path: &stored_path,
        receipt_mime: &mime,
        receipt_size_bytes: size_bytes,
        receipt_sha256: &sha256_hex,
        status: DepositStatus::Pending,
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "wallet.deposit.submitted".to_owned(),
        target_type: Some("bank_deposit".to_owned()),
        target_id: Some(deposit.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "amount_minor": deposit.amount_minor,
            "currency": deposit.currency,
            "transfer_reference": deposit.transfer_reference,
            "receipt_sha256": deposit.receipt_sha256,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(deposit)
}

pub async fn approve_deposit(admin: &User, deposit_id: i64, ctx: RequestContext) -> laravel::Result<BankDeposit> {
    let admin_id = admin.id;

    let approved = db::transaction_with_attempts(3, async move |_| {
        let mut deposit = db::query!("SELECT * FROM bank_deposits WHERE id = {deposit_id} FOR UPDATE")
            .select_as::<BankDeposit>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if deposit.status != DepositStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Only pending deposits can be approved.".to_owned(),
            }
            .into());
        }

        let target_user = User::find_or_fail(deposit.user_id).await?;
        if target_user.is_deactivated() {
            return Err(DomainError::AccountDeactivated.into());
        }
        if target_user.is_frozen() {
            return Err(DomainError::AccountFrozen {
                reason: target_user
                    .frozen_reason
                    .unwrap_or_else(|| "Account frozen by administration.".to_owned()),
            }
            .into());
        }

        let user_wallet = engine::ensure_user_main_wallet(target_user.id, &deposit.currency).await?;
        let clearing = engine::get_system_account(AccountType::SystemDepositClearing, &deposit.currency).await?;

        let post_req = PostTransactionRequest {
            idempotency_key: format!("deposit:{deposit_id}:approve"),
            kind: LedgerTransactionKind::Deposit,
            reference_type: Some("bank_deposit".to_owned()),
            reference_id: Some(deposit.id),
            description: Some(format!("Bank deposit approved ({})", deposit.transfer_reference)),
            metadata_json: Some(json!({
                "deposit_id": deposit.id,
                "approved_by_user_id": admin_id,
                "transfer_reference": deposit.transfer_reference,
            })),
            created_by_user_id: Some(admin_id),
            legs: vec![
                PostingLeg {
                    account_id: clearing.id,
                    direction: EntryDirection::Debit,
                    amount_minor: deposit.amount_minor,
                    currency: deposit.currency.clone(),
                },
                PostingLeg {
                    account_id: user_wallet.id,
                    direction: EntryDirection::Credit,
                    amount_minor: deposit.amount_minor,
                    currency: deposit.currency.clone(),
                },
            ],
        };

        let ledger_tx = engine::post_transaction_in_tx(&post_req).await?;
        let now = laravel::now().timestamp();

        update!(deposit {
            status: DepositStatus::Approved,
            reviewed_by_user_id: Some(admin_id),
            reviewed_at: Some(now),
            ledger_transaction_id: Some(ledger_tx.id),
        })
        .await?;

        Ok(deposit)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(admin.id),
        action: "admin.deposit.approved".to_owned(),
        target_type: Some("bank_deposit".to_owned()),
        target_id: Some(approved.id.to_string()),
        before_json: Some(json!({ "status": "pending" })),
        after_json: Some(json!({
            "status": "approved",
            "amount_minor": approved.amount_minor,
            "currency": approved.currency,
            "ledger_transaction_id": approved.ledger_transaction_id,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    crate::modules::notifications::service::notify_best_effort(crate::modules::notifications::service::NotifyPayload {
        user_id: approved.user_id,
        kind: "deposit_approved",
        title: "Bank Deposit Approved".to_owned(),
        body: format!(
            "Your deposit of {} {} ({}) has been credited to your wallet.",
            approved.amount_minor, approved.currency, approved.transfer_reference
        ),
        data: Some(json!({
            "deposit_id": approved.id,
            "amount_minor": approved.amount_minor,
            "currency": approved.currency,
        })),
        send_email: true,
    })
    .await;

    Ok(approved)
}

pub async fn reject_deposit(
    admin: &User,
    deposit_id: i64,
    reason: String,
    ctx: RequestContext,
) -> laravel::Result<BankDeposit> {
    let clean_reason = reason.trim().to_owned();
    let admin_id = admin.id;

    let rejected = db::transaction(async move |_| {
        let mut deposit = db::query!("SELECT * FROM bank_deposits WHERE id = {deposit_id} FOR UPDATE")
            .select_as::<BankDeposit>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if deposit.status != DepositStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Only pending deposits can be rejected.".to_owned(),
            }
            .into());
        }

        let now = laravel::now().timestamp();
        update!(deposit {
            status: DepositStatus::Rejected,
            rejection_reason: Some(clean_reason.clone()),
            reviewed_by_user_id: Some(admin_id),
            reviewed_at: Some(now),
        })
        .await?;

        Ok(deposit)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(admin.id),
        action: "admin.deposit.rejected".to_owned(),
        target_type: Some("bank_deposit".to_owned()),
        target_id: Some(rejected.id.to_string()),
        before_json: Some(json!({ "status": "pending" })),
        after_json: Some(json!({
            "status": "rejected",
            "rejection_reason": rejected.rejection_reason,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    crate::modules::notifications::service::notify_best_effort(crate::modules::notifications::service::NotifyPayload {
        user_id: rejected.user_id,
        kind: "deposit_rejected",
        title: "Bank Deposit Rejected".to_owned(),
        body: format!(
            "Your bank deposit ({}) was rejected: {}",
            rejected.transfer_reference,
            rejected.rejection_reason.as_deref().unwrap_or("No reason provided")
        ),
        data: Some(json!({
            "deposit_id": rejected.id,
            "reason": rejected.rejection_reason,
        })),
        send_email: true,
    })
    .await;

    Ok(rejected)
}
