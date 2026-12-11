use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use serde_json::json;

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::ledger::engine;
use crate::modules::ledger::fx;
use crate::modules::ledger::models::{Currency, ExchangeRate, ExchangeRateRevision};
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

pub async fn create_currency(
    actor: &User,
    code: String,
    name: String,
    symbol: String,
    minor_unit_digits: i16,
    is_active: bool,
    ctx: RequestContext,
) -> laravel::Result<Currency> {
    let code = code.trim().to_uppercase();
    if !crate::shared::is_valid_currency_code(&code) {
        return Err(DomainError::CurrencyUnsupported { code }.into());
    }

    if !(0..=6).contains(&minor_unit_digits) {
        return Err(DomainError::InvalidStateTransition {
            message: "minor_unit_digits must be between 0 and 6.".to_owned(),
        }
        .into());
    }

    if Currency::query()
        .filter(Currency::code.eq(&code))
        .first()
        .await?
        .is_some()
    {
        return Err(DomainError::InvalidStateTransition {
            message: format!("Currency {code} already exists."),
        }
        .into());
    }

    let clean_name = name.trim().to_owned();
    let clean_symbol = symbol.trim().to_owned();

    let currency = db::transaction(async |_| {
        let created = create!(Currency {
            code: &code,
            name: &clean_name,
            symbol: &clean_symbol,
            minor_unit_digits: minor_unit_digits,
            is_base: false,
            is_active: is_active,
        })
        .await?;

        if created.is_active {
            engine::ensure_system_accounts(&created.code).await?;
        }

        Ok(created)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.currency.created".to_owned(),
        target_type: Some("currency".to_owned()),
        target_id: Some(currency.code.clone()),
        before_json: None,
        after_json: Some(serde_json::to_value(&currency)?),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(currency)
}

pub async fn update_currency(
    actor: &User,
    code: String,
    name: Option<String>,
    symbol: Option<String>,
    is_active: Option<bool>,
    ctx: RequestContext,
) -> laravel::Result<Currency> {
    let code = code.trim().to_uppercase();
    let mut currency = Currency::query()
        .filter(Currency::code.eq(&code))
        .first()
        .await?
        .ok_or_else(|| DomainError::CurrencyUnsupported { code: code.clone() })?;

    if currency.is_base && is_active == Some(false) {
        return Err(DomainError::InvalidStateTransition {
            message: "The system base currency cannot be deactivated.".to_owned(),
        }
        .into());
    }

    let before_json = serde_json::to_value(&currency)?;
    let next_name = name.unwrap_or_else(|| currency.name.clone());
    let next_symbol = symbol.unwrap_or_else(|| currency.symbol.clone());
    let next_active = is_active.unwrap_or(currency.is_active);

    let updated = db::transaction(async |_| {
        update!(currency {
            name: next_name.trim(),
            symbol: next_symbol.trim(),
            is_active: next_active,
        })
        .await?;

        if currency.is_active {
            engine::ensure_system_accounts(&currency.code).await?;
        }

        Ok(currency)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.currency.updated".to_owned(),
        target_type: Some("currency".to_owned()),
        target_id: Some(updated.code.clone()),
        before_json: Some(before_json),
        after_json: Some(serde_json::to_value(&updated)?),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(updated)
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_exchange_rate(
    actor: &User,
    base_currency: String,
    quote_currency: String,
    rate: Decimal,
    spread_bps: i32,
    is_active: bool,
    reason: Option<String>,
    ctx: RequestContext,
) -> laravel::Result<ExchangeRate> {
    let base = fx::get_active_currency(&base_currency).await?.code;
    let quote = fx::get_active_currency(&quote_currency).await?.code;

    if base == quote {
        return Err(DomainError::InvalidStateTransition {
            message: "base_currency and quote_currency must be distinct.".to_owned(),
        }
        .into());
    }

    let zero: Decimal = "0".parse()?;
    if rate <= zero || !(0..=2000).contains(&spread_bps) {
        return Err(DomainError::InvalidStateTransition {
            message: "Rate must be positive and spread_bps between 0 and 2000.".to_owned(),
        }
        .into());
    }

    let clean_reason = reason.map(|r| r.trim().to_owned()).filter(|r| !r.is_empty());
    let normalized_rate = rate.round(8);
    let actor_id = actor.id;

    let (saved, before_json) = db::transaction(async |_| {
        let existing = ExchangeRate::query()
            .filter(ExchangeRate::base_currency.eq(&base) & ExchangeRate::quote_currency.eq(&quote))
            .first()
            .await?;

        let (record, before) = if let Some(mut row) = existing {
            let before = Some(serde_json::to_value(&row)?);
            update!(row {
                rate: normalized_rate.clone(),
                spread_bps: spread_bps,
                is_active: is_active,
                updated_by_user_id: Some(actor_id),
            })
            .await?;
            (row, before)
        } else {
            let row = create!(ExchangeRate {
                base_currency: &base,
                quote_currency: &quote,
                rate: normalized_rate.clone(),
                spread_bps: spread_bps,
                is_active: is_active,
                updated_by_user_id: Some(actor_id),
            })
            .await?;
            (row, None)
        };

        create!(ExchangeRateRevision {
            exchange_rate_id: record.id,
            base_currency: &record.base_currency,
            quote_currency: &record.quote_currency,
            rate: record.rate.clone(),
            spread_bps: record.spread_bps,
            changed_by_user_id: Some(actor_id),
            reason: clean_reason.clone(),
        })
        .await?;

        Ok((record, before))
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.exchange_rate.upserted".to_owned(),
        target_type: Some("exchange_rate".to_owned()),
        target_id: Some(saved.id.to_string()),
        before_json,
        after_json: Some(json!({ "exchange_rate": saved, "reason": clean_reason })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(saved)
}
