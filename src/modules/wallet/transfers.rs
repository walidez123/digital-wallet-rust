use laravel::config;
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::wallet::WalletConfig;
use crate::modules::admin::settings::{self, WalletSettingsSnapshot};
use crate::modules::identity::actions::{self, RequestContext, normalize_mobile};
use crate::modules::identity::models::User;
use crate::modules::ledger::engine::{self, PostTransactionRequest, PostingLeg};
use crate::modules::ledger::fx::{self, FxQuote};
use crate::modules::ledger::models::{AccountType, EntryDirection, LedgerTransactionKind};
use crate::modules::wallet::limits::{self, LimitSnapshot};
use crate::modules::wallet::models::{Transfer, TransferStatus};
use crate::shared::audit::{self, AuditRecord};
use crate::shared::{DomainError, Money};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransferQuote {
    pub sender_currency: String,
    pub recipient_currency: String,
    pub amount_minor: i64,
    pub fee_minor: i64,
    pub total_debit_minor: i64,
    pub recipient_amount_minor: i64,
    pub base_amount_usd_minor: i64,
    pub fx: Option<FxQuote>,
    pub limits: LimitSnapshot,
}

pub async fn resolve_recipient(identifier: &str) -> laravel::Result<User> {
    let trimmed = identifier.trim();
    if trimmed.is_empty() {
        return Err(laravel::abort(404));
    }

    let username_candidate = trimmed.trim_start_matches('@').to_lowercase();
    if let Some(user) = User::query()
        .filter(User::username.eq(&username_candidate))
        .first()
        .await?
    {
        return Ok(user);
    }

    if let Ok(mobile) = normalize_mobile(trimmed)
        && let Some(user) = User::query().filter(User::mobile.eq(&mobile)).first().await?
    {
        return Ok(user);
    }

    Err(laravel::abort(404))
}

async fn build_quote(
    sender: &User,
    recipient: &User,
    amount_minor: i64,
    settings: &WalletSettingsSnapshot,
) -> laravel::Result<TransferQuote> {
    if amount_minor <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Transfer amount must be greater than zero.".to_owned(),
        }
        .into());
    }

    if sender.id == recipient.id {
        return Err(DomainError::SelfActionForbidden.into());
    }

    if recipient.is_deactivated() {
        return Err(DomainError::InvalidStateTransition {
            message: "Recipient account is deactivated.".to_owned(),
        }
        .into());
    }

    if recipient.is_frozen() {
        return Err(DomainError::InvalidStateTransition {
            message: "Recipient account is temporarily frozen.".to_owned(),
        }
        .into());
    }

    let fee_money = Money::from_minor(amount_minor).fee_from_bps(0, settings.p2p_fee_bps, None, None)?;
    let total_debit_minor = amount_minor
        .checked_add(fee_money.minor())
        .ok_or(DomainError::ArithmeticOverflow)?;

    let (recipient_amount_minor, fx_quote) = if sender.default_currency == recipient.default_currency {
        (amount_minor, None)
    } else {
        let quote = fx::quote_conversion(&sender.default_currency, &recipient.default_currency, amount_minor).await?;
        if quote.to_amount_minor <= 0 {
            return Err(DomainError::InvalidStateTransition {
                message: "Transfer amount is too small after FX conversion.".to_owned(),
            }
            .into());
        }
        (quote.to_amount_minor, Some(quote))
    };

    let base_amount_usd_minor = fx::normalize_to_base_minor(amount_minor, &sender.default_currency).await?;
    let limits = limits::snapshot_for_user(sender, settings).await?;

    Ok(TransferQuote {
        sender_currency: sender.default_currency.clone(),
        recipient_currency: recipient.default_currency.clone(),
        amount_minor,
        fee_minor: fee_money.minor(),
        total_debit_minor,
        recipient_amount_minor,
        base_amount_usd_minor,
        fx: fx_quote,
        limits,
    })
}

pub async fn quote_transfer(
    sender: &User,
    recipient_identifier: &str,
    amount_minor: i64,
) -> laravel::Result<TransferQuote> {
    let recipient = resolve_recipient(recipient_identifier).await?;
    let settings = settings::get_settings().await?;
    build_quote(sender, &recipient, amount_minor, &settings).await
}

fn verify_transfer_idempotency(existing: &Transfer, sender_id: i64) -> Result<(), DomainError> {
    if existing.sender_user_id == sender_id {
        Ok(())
    } else {
        Err(DomainError::DuplicateRequest)
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn execute_transfer(
    sender: &mut User,
    recipient_identifier: &str,
    amount_minor: i64,
    pin: &str,
    idempotency_key: String,
    expected_rate: Option<Decimal>,
    note: Option<String>,
    ctx: RequestContext,
) -> laravel::Result<Transfer> {
    let idem_key = idempotency_key.trim().to_owned();
    if idem_key.is_empty() {
        return Err(DomainError::DuplicateRequest.into());
    }

    if let Some(existing) = Transfer::query()
        .filter(Transfer::idempotency_key.eq(&idem_key))
        .first()
        .await?
    {
        verify_transfer_idempotency(&existing, sender.id)?;
        return Ok(existing);
    }

    actions::verify_pin(sender, pin).await?;

    let recipient = resolve_recipient(recipient_identifier).await?;
    let settings = settings::get_settings().await?;
    let quote = build_quote(sender, &recipient, amount_minor, &settings).await?;

    if let (Some(expected), Some(fx_quote)) = (&expected_rate, &quote.fx) {
        let cfg = config();
        let wallet_cfg = cfg.section::<WalletConfig>();
        fx::check_rate_drift(expected, &fx_quote.effective_rate, wallet_cfg.fx_drift_tolerance_bps)?;
    }

    let sender_wallet = engine::ensure_user_main_wallet(sender.id, &quote.sender_currency).await?;
    let recipient_wallet = engine::ensure_user_main_wallet(recipient.id, &quote.recipient_currency).await?;

    let clean_note = note.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());

    let mut legs = Vec::new();
    let kind = if let Some(fx_quote) = &quote.fx {
        let fee_sys = engine::get_system_account(AccountType::SystemFeeRevenue, &quote.sender_currency).await?;
        let fx_clear_from = engine::get_system_account(AccountType::SystemFxClearing, &quote.sender_currency).await?;
        let fx_clear_to = engine::get_system_account(AccountType::SystemFxClearing, &quote.recipient_currency).await?;
        let fx_spread_to = engine::get_system_account(AccountType::SystemFxSpread, &quote.recipient_currency).await?;

        legs.push(PostingLeg {
            account_id: sender_wallet.id,
            direction: EntryDirection::Debit,
            amount_minor: quote.total_debit_minor,
            currency: quote.sender_currency.clone(),
        });
        legs.push(PostingLeg {
            account_id: fx_clear_from.id,
            direction: EntryDirection::Credit,
            amount_minor: quote.amount_minor,
            currency: quote.sender_currency.clone(),
        });
        if quote.fee_minor > 0 {
            legs.push(PostingLeg {
                account_id: fee_sys.id,
                direction: EntryDirection::Credit,
                amount_minor: quote.fee_minor,
                currency: quote.sender_currency.clone(),
            });
        }

        legs.push(PostingLeg {
            account_id: fx_clear_to.id,
            direction: EntryDirection::Debit,
            amount_minor: fx_quote.gross_converted_minor,
            currency: quote.recipient_currency.clone(),
        });
        legs.push(PostingLeg {
            account_id: recipient_wallet.id,
            direction: EntryDirection::Credit,
            amount_minor: quote.recipient_amount_minor,
            currency: quote.recipient_currency.clone(),
        });
        if fx_quote.spread_minor > 0 {
            legs.push(PostingLeg {
                account_id: fx_spread_to.id,
                direction: EntryDirection::Credit,
                amount_minor: fx_quote.spread_minor,
                currency: quote.recipient_currency.clone(),
            });
        }

        LedgerTransactionKind::P2pCrossCurrencyTransfer
    } else {
        let fee_sys = engine::get_system_account(AccountType::SystemFeeRevenue, &quote.sender_currency).await?;

        legs.push(PostingLeg {
            account_id: sender_wallet.id,
            direction: EntryDirection::Debit,
            amount_minor: quote.total_debit_minor,
            currency: quote.sender_currency.clone(),
        });
        legs.push(PostingLeg {
            account_id: recipient_wallet.id,
            direction: EntryDirection::Credit,
            amount_minor: quote.recipient_amount_minor,
            currency: quote.recipient_currency.clone(),
        });
        if quote.fee_minor > 0 {
            legs.push(PostingLeg {
                account_id: fee_sys.id,
                direction: EntryDirection::Credit,
                amount_minor: quote.fee_minor,
                currency: quote.sender_currency.clone(),
            });
        }

        LedgerTransactionKind::P2pTransfer
    };

    let sender_snapshot = sender.clone();
    let settings_snapshot = settings.clone();
    let quote_snapshot = quote.clone();
    let idem_clone = idem_key.clone();
    let legs_clone = legs;
    let note_clone = clean_note.clone();
    let sender_wallet_id = sender_wallet.id;
    let recipient_id = recipient.id;

    let result = db::transaction_with_attempts(3, async move |_| {
        if let Some(existing) = Transfer::query()
            .filter(Transfer::idempotency_key.eq(&idem_clone))
            .first()
            .await?
        {
            verify_transfer_idempotency(&existing, sender_snapshot.id)?;
            return Ok(existing);
        }

        // Lock sender wallet row before limit check to serialize concurrent outgoing limit consumption.
        let _: i64 = db::query!("SELECT id FROM ledger_accounts WHERE id = {sender_wallet_id} FOR UPDATE")
            .select_as::<i64>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| DomainError::InvalidStateTransition {
                message: "Sender wallet ledger account not found.".to_owned(),
            })?;

        limits::check_outgoing_limit(
            &sender_snapshot,
            quote_snapshot.base_amount_usd_minor,
            &settings_snapshot,
        )
        .await?;

        let post_req = PostTransactionRequest {
            idempotency_key: format!("transfer:{idem_clone}"),
            kind,
            reference_type: Some("transfer".to_owned()),
            reference_id: None,
            description: Some(format!("P2P transfer to user {recipient_id}")),
            metadata_json: Some(json!({
                "sender_user_id": sender_snapshot.id,
                "recipient_user_id": recipient_id,
                "fee_minor": quote_snapshot.fee_minor,
            })),
            created_by_user_id: Some(sender_snapshot.id),
            legs: legs_clone.clone(),
        };

        let ledger_tx = engine::post_transaction_in_tx(&post_req).await?;

        let fx_rate_used = quote_snapshot.fx.as_ref().map(|f| f.effective_rate.clone());
        let fx_spread_bps = quote_snapshot.fx.as_ref().map_or(0, |f| f.spread_bps);
        let fx_spread_minor = quote_snapshot.fx.as_ref().map_or(0, |f| f.spread_minor);

        let transfer = create!(Transfer {
            idempotency_key: &idem_clone,
            sender_user_id: sender_snapshot.id,
            recipient_user_id: recipient_id,
            sender_currency: &quote_snapshot.sender_currency,
            recipient_currency: &quote_snapshot.recipient_currency,
            amount_minor: quote_snapshot.amount_minor,
            fee_minor: quote_snapshot.fee_minor,
            total_debit_minor: quote_snapshot.total_debit_minor,
            recipient_amount_minor: quote_snapshot.recipient_amount_minor,
            fx_rate_used: fx_rate_used,
            fx_spread_bps: fx_spread_bps,
            fx_spread_minor: fx_spread_minor,
            base_amount_usd_minor: quote_snapshot.base_amount_usd_minor,
            note: note_clone.clone(),
            status: TransferStatus::Completed,
            ledger_transaction_id: ledger_tx.id,
        })
        .await?;

        Ok(transfer)
    })
    .await;

    let transfer = match result {
        Ok(t) => t,
        Err(err) if db::is_unique_violation(&err) => {
            if let Some(existing) = Transfer::query()
                .filter(Transfer::idempotency_key.eq(&idem_key))
                .first()
                .await?
            {
                verify_transfer_idempotency(&existing, sender.id)?;
                return Ok(existing);
            }
            return Err(err);
        }
        Err(err) => return Err(err),
    };

    audit::record(AuditRecord {
        actor_user_id: Some(sender.id),
        action: "wallet.transfer.completed".to_owned(),
        target_type: Some("transfer".to_owned()),
        target_id: Some(transfer.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "recipient_user_id": transfer.recipient_user_id,
            "sender_currency": transfer.sender_currency,
            "recipient_currency": transfer.recipient_currency,
            "amount_minor": transfer.amount_minor,
            "fee_minor": transfer.fee_minor,
            "recipient_amount_minor": transfer.recipient_amount_minor,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    crate::modules::notifications::service::notify_best_effort(crate::modules::notifications::service::NotifyPayload {
        user_id: transfer.recipient_user_id,
        kind: "p2p_transfer_received",
        title: "Money Received".to_owned(),
        body: format!(
            "You received {} {} from @{}.",
            transfer.recipient_amount_minor, transfer.recipient_currency, sender.username
        ),
        data: Some(json!({
            "transfer_id": transfer.id,
            "sender_user_id": sender.id,
            "recipient_amount_minor": transfer.recipient_amount_minor,
            "recipient_currency": transfer.recipient_currency,
        })),
        send_email: false,
    })
    .await;

    Ok(transfer)
}
