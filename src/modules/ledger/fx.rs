use std::str::FromStr;

use laravel::numeric::Decimal;
use serde::{Deserialize, Serialize};

use crate::modules::ledger::models::{Currency, ExchangeRate};
use crate::shared::DomainError;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FxQuote {
    pub from_currency: String,
    pub to_currency: String,
    pub mid_rate: Decimal,
    pub effective_rate: Decimal,
    pub spread_bps: i32,
    pub from_amount_minor: i64,
    pub gross_converted_minor: i64,
    pub to_amount_minor: i64,
    pub spread_minor: i64,
}

fn dec_i64(value: i64) -> Result<Decimal, DomainError> {
    Decimal::from_str(&value.to_string()).map_err(|_| DomainError::ArithmeticOverflow)
}

fn pow10_decimal(digits: i16) -> Result<Decimal, DomainError> {
    if !(0..=8).contains(&digits) {
        return Err(DomainError::ArithmeticOverflow);
    }
    let text = format!("1{}", "0".repeat(digits as usize));
    Decimal::from_str(&text).map_err(|_| DomainError::ArithmeticOverflow)
}

pub async fn get_active_currency(code: &str) -> laravel::Result<Currency> {
    let normalized = code.trim().to_uppercase();
    if !crate::shared::is_valid_currency_code(&normalized) {
        return Err(DomainError::CurrencyUnsupported { code: normalized }.into());
    }

    let currency = Currency::query()
        .filter(Currency::code.eq(&normalized) & Currency::is_active.eq(true))
        .first()
        .await?;

    currency.ok_or_else(|| DomainError::CurrencyUnsupported { code: normalized }.into())
}

pub async fn base_currency() -> laravel::Result<Currency> {
    let base = Currency::query()
        .filter(Currency::is_base.eq(true) & Currency::is_active.eq(true))
        .first()
        .await?;

    base.ok_or_else(|| {
        DomainError::CurrencyUnsupported {
            code: "BASE".to_string(),
        }
        .into()
    })
}

/// Resolves direct or inverse rate between two distinct currency codes without bridging.
async fn lookup_pair_rate(from: &str, to: &str) -> laravel::Result<Option<(Decimal, i32)>> {
    if let Some(direct) = ExchangeRate::query()
        .filter(
            ExchangeRate::base_currency.eq(from)
                & ExchangeRate::quote_currency.eq(to)
                & ExchangeRate::is_active.eq(true),
        )
        .first()
        .await?
    {
        return Ok(Some((direct.rate, direct.spread_bps)));
    }

    if let Some(inverse) = ExchangeRate::query()
        .filter(
            ExchangeRate::base_currency.eq(to)
                & ExchangeRate::quote_currency.eq(from)
                & ExchangeRate::is_active.eq(true),
        )
        .first()
        .await?
    {
        if inverse.rate.is_zero() {
            return Ok(None);
        }
        let one = dec_i64(1)?;
        let inv_rate = (one / inverse.rate).round(8);
        return Ok(Some((inv_rate, inverse.spread_bps)));
    }

    Ok(None)
}

/// Resolves the mid-market rate and spread (in basis points) between two active currencies.
/// Lookup order: identity -> direct pair -> inverse pair -> bridge via the active base currency.
pub async fn resolve_rate(from: &str, to: &str) -> laravel::Result<(Decimal, i32)> {
    let from_cur = get_active_currency(from).await?;
    let to_cur = get_active_currency(to).await?;

    if from_cur.code == to_cur.code {
        return Ok((Decimal::from_str("1.00000000")?, 0));
    }

    if let Some(pair) = lookup_pair_rate(&from_cur.code, &to_cur.code).await? {
        return Ok(pair);
    }

    let base = base_currency().await?;
    if from_cur.code != base.code
        && to_cur.code != base.code
        && let (Some((r1, s1)), Some((r2, s2))) = (
            lookup_pair_rate(&from_cur.code, &base.code).await?,
            lookup_pair_rate(&base.code, &to_cur.code).await?,
        )
    {
        let bridged_rate = (r1 * r2).round(8);
        let spread = s1.saturating_add(s2).clamp(0, 2000);
        return Ok((bridged_rate, spread));
    }

    Err(DomainError::CurrencyUnsupported {
        code: format!("{}->{}", from_cur.code, to_cur.code),
    }
    .into())
}

pub fn apply_spread(mid_rate: &Decimal, spread_bps: i32) -> Result<Decimal, DomainError> {
    if !(0..=2000).contains(&spread_bps) || *mid_rate <= dec_i64(0)? {
        return Err(DomainError::ArithmeticOverflow);
    }
    let factor = dec_i64(10_000 - i64::from(spread_bps))?;
    let bps = dec_i64(10_000)?;
    Ok(((mid_rate.clone() * factor) / bps).round(8))
}

pub fn convert_minor_exact(
    amount_minor: i64,
    rate: &Decimal,
    from_digits: i16,
    to_digits: i16,
) -> Result<i64, DomainError> {
    if amount_minor < 0 {
        return Err(DomainError::ArithmeticOverflow);
    }
    if amount_minor == 0 {
        return Ok(0);
    }
    if *rate <= dec_i64(0)? {
        return Err(DomainError::ArithmeticOverflow);
    }

    let amount_dec = dec_i64(amount_minor)?;
    let from_scale = pow10_decimal(from_digits)?;
    let to_scale = pow10_decimal(to_digits)?;

    let converted = ((amount_dec * rate.clone() * to_scale) / from_scale).round(0);
    converted.to_i64().ok_or(DomainError::ArithmeticOverflow)
}

pub async fn quote_conversion(
    from_currency: &str,
    to_currency: &str,
    from_amount_minor: i64,
) -> laravel::Result<FxQuote> {
    if from_amount_minor <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Conversion amount must be greater than zero.".to_string(),
        }
        .into());
    }

    let from_cur = get_active_currency(from_currency).await?;
    let to_cur = get_active_currency(to_currency).await?;

    let (mid_rate, spread_bps) = resolve_rate(&from_cur.code, &to_cur.code).await?;
    let effective_rate = apply_spread(&mid_rate, spread_bps)?;

    let gross_converted_minor = convert_minor_exact(
        from_amount_minor,
        &mid_rate,
        from_cur.minor_unit_digits,
        to_cur.minor_unit_digits,
    )?;
    let raw_net_minor = convert_minor_exact(
        from_amount_minor,
        &effective_rate,
        from_cur.minor_unit_digits,
        to_cur.minor_unit_digits,
    )?;

    let to_amount_minor = raw_net_minor.min(gross_converted_minor);
    let spread_minor = gross_converted_minor
        .checked_sub(to_amount_minor)
        .ok_or(DomainError::ArithmeticOverflow)?;

    Ok(FxQuote {
        from_currency: from_cur.code,
        to_currency: to_cur.code,
        mid_rate,
        effective_rate,
        spread_bps,
        from_amount_minor,
        gross_converted_minor,
        to_amount_minor,
        spread_minor,
    })
}

pub async fn normalize_to_base_minor(amount_minor: i64, from_currency: &str) -> laravel::Result<i64> {
    if amount_minor == 0 {
        return Ok(0);
    }
    let from_cur = get_active_currency(from_currency).await?;
    let base = base_currency().await?;
    if from_cur.code == base.code {
        return Ok(amount_minor);
    }

    let (mid_rate, _) = resolve_rate(&from_cur.code, &base.code).await?;
    Ok(convert_minor_exact(
        amount_minor,
        &mid_rate,
        from_cur.minor_unit_digits,
        base.minor_unit_digits,
    )?)
}

pub fn check_rate_drift(
    expected_rate: &Decimal,
    current_rate: &Decimal,
    tolerance_bps: i32,
) -> Result<(), DomainError> {
    let zero = dec_i64(0)?;
    if *expected_rate <= zero || *current_rate <= zero || tolerance_bps < 0 {
        return Err(DomainError::RateDriftExceeded);
    }

    let diff = (current_rate.clone() - expected_rate.clone()).abs();
    let drift_bps = (diff * dec_i64(10_000)?) / expected_rate.clone();
    if drift_bps > dec_i64(i64::from(tolerance_bps))? {
        return Err(DomainError::RateDriftExceeded);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use laravel::numeric::Decimal;

    use super::{apply_spread, check_rate_drift, convert_minor_exact};

    #[test]
    fn converts_minor_units_without_floats() {
        let rate = Decimal::from_str("50.00000000").expect("valid decimal");
        // $10.00 USD (1000 minor, 2 digits) -> 500.00 EGP (50000 minor, 2 digits)
        let egp = convert_minor_exact(1000, &rate, 2, 2).expect("conversion succeeds");
        assert_eq!(egp, 50_000);

        // Inverse: 500.00 EGP at 0.02000000 -> $10.00 USD
        let inv = Decimal::from_str("0.02000000").expect("valid decimal");
        let usd = convert_minor_exact(50_000, &inv, 2, 2).expect("conversion succeeds");
        assert_eq!(usd, 1000);
    }

    #[test]
    fn converts_across_different_minor_unit_scales() {
        let rate = Decimal::from_str("150.00000000").expect("valid decimal");
        // $10.00 USD (2 digits) -> 1500 JPY (0 digits)
        let jpy = convert_minor_exact(1000, &rate, 2, 0).expect("conversion succeeds");
        assert_eq!(jpy, 1500);
    }

    #[test]
    fn applies_spread_and_enforces_drift_tolerance() {
        let mid = Decimal::from_str("50.00000000").expect("valid decimal");
        // 50 bps = 0.5% -> 49.75000000
        let effective = apply_spread(&mid, 50).expect("spread succeeds");
        assert_eq!(effective, Decimal::from_str("49.75000000").unwrap());

        assert!(check_rate_drift(&mid, &Decimal::from_str("50.25").unwrap(), 50).is_ok());
        assert!(check_rate_drift(&mid, &Decimal::from_str("50.30").unwrap(), 50).is_err());
    }
}
