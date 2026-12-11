use laravel::prelude::*;
use serde_json::json;

use crate::modules::ledger::fx;
use crate::modules::ledger::models::{Currency, ExchangeRate};

#[laravel::query]
pub struct QuoteQuery {
    pub from: String,
    pub to: String,
    pub amount_minor: i64,
}

pub async fn list_currencies() -> laravel::Result<Response> {
    let currencies = Currency::query()
        .filter(Currency::is_active.eq(true))
        .order_by(Currency::code)
        .get()
        .await?;

    let rates = ExchangeRate::query()
        .filter(ExchangeRate::is_active.eq(true))
        .order_by(ExchangeRate::base_currency)
        .get()
        .await?;

    Ok(Json(json!({
        "currencies": currencies,
        "exchange_rates": rates,
    }))
    .into_response())
}

pub async fn quote(Query(input): Query<QuoteQuery>) -> laravel::Result<Response> {
    let quote = fx::quote_conversion(&input.from, &input.to, input.amount_minor).await?;
    Ok(Json(json!({ "quote": quote })).into_response())
}
