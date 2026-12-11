use laravel::http::{Download, NoContent, UploadedFile};
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::modules::admin::settings;
use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::ledger::models::LedgerTransactionKind;
use crate::modules::wallet::deposits;
use crate::modules::wallet::models::{BankDeposit, Transfer, WithdrawalRequest};
use crate::modules::wallet::statements;
use crate::modules::wallet::transfers;
use crate::modules::wallet::withdrawals::{self, BankDetailsInput};
use crate::shared::DomainError;

#[laravel::query]
pub struct TransactionsQuery {
    pub kind: Option<LedgerTransactionKind>,
    #[default = 25]
    #[validate(min_value(1), max_value(100))]
    pub limit: i64,
    #[default = 0]
    #[validate(min_value(0))]
    pub offset: i64,
}

#[laravel::query]
pub struct StatementCsvQuery {
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateBankAccountInput {
    #[validate(required, max_length(120))]
    pub bank_name: String,
    #[validate(required, max_length(120))]
    pub account_holder_name: String,
    #[validate(required, max_length(64))]
    pub account_number: String,
    #[validate(max_length(64))]
    pub iban: Option<String>,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub currency: String,
    pub is_default: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SubmitDepositInput {
    #[validate(required, min_value(1))]
    pub amount_minor: i64,
    #[validate(required, max_length(120))]
    pub sender_bank_name: String,
    #[validate(required, max_length(120))]
    pub sender_account_name: String,
    #[validate(required, max_length(120))]
    pub transfer_reference: String,
    #[validate(required, mimes("png", "jpg", "jpeg", "webp", "pdf"), max_kilobytes(5120))]
    pub receipt: UploadedFile,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TransferQuoteInput {
    #[validate(required, max_length(120))]
    pub recipient: String,
    #[validate(required, min_value(1))]
    pub amount_minor: i64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ExecuteTransferInput {
    #[validate(required, max_length(120))]
    pub recipient: String,
    #[validate(required, min_value(1))]
    pub amount_minor: i64,
    #[validate(required, min_length(4), max_length(6))]
    pub pin: String,
    #[validate(max_length(128))]
    pub idempotency_key: Option<String>,
    pub expected_rate: Option<Decimal>,
    #[validate(max_length(280))]
    pub note: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RequestWithdrawalInput {
    #[validate(required, min_value(1))]
    pub amount_minor: i64,
    pub bank_account_id: Option<i64>,
    #[validate(max_length(120))]
    pub bank_name: Option<String>,
    #[validate(max_length(120))]
    pub account_holder_name: Option<String>,
    #[validate(max_length(64))]
    pub account_number: Option<String>,
    #[validate(max_length(64))]
    pub iban: Option<String>,
    #[validate(required, min_length(4), max_length(6))]
    pub pin: String,
    #[validate(max_length(128))]
    pub idempotency_key: Option<String>,
}

fn extract_idempotency_key(request: &Request, body_key: Option<String>) -> Result<String, DomainError> {
    let from_header = request
        .header("idempotency-key")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let from_body = body_key.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

    from_header.or(from_body).ok_or(DomainError::DuplicateRequest)
}

pub async fn summary(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let data = statements::wallet_summary(&user).await?;
    Ok(Json(json!({ "wallet": data })))
}

pub async fn deposit_instructions(Authenticated(_user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let current = settings::get_settings().await?;
    Ok(Json(json!({
        "deposit_bank_accounts": current.deposit_bank_accounts_json,
    })))
}

pub async fn list_transactions(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<TransactionsQuery>,
) -> laravel::Result<Json<Value>> {
    let entries = statements::user_transactions(user.id, query.kind, query.limit, query.offset).await?;
    Ok(Json(json!({ "transactions": entries })))
}

pub async fn transaction_receipt(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let receipt = statements::transaction_receipt(user.id, id).await?;
    Ok(Json(json!({ "receipt": receipt })))
}

pub async fn download_csv_statement(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<StatementCsvQuery>,
) -> laravel::Result<Download> {
    let (filename, csv_text) = statements::export_csv_statement(&user, query.from, query.to).await?;
    Ok(Download::new(filename, csv_text))
}

pub async fn list_bank_accounts(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let accounts = withdrawals::list_bank_accounts(user.id).await?;
    Ok(Json(json!({ "bank_accounts": accounts })))
}

pub async fn store_bank_account(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<CreateBankAccountInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let account = withdrawals::create_bank_account(
        &user,
        form.bank_name,
        form.account_holder_name,
        form.account_number,
        form.iban,
        form.currency,
        form.is_default.unwrap_or(false),
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "bank_account": account }))))
}

pub async fn destroy_bank_account(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<NoContent> {
    withdrawals::delete_bank_account(&user, id).await?;
    Ok(NoContent)
}

pub async fn list_deposits(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Paginator<BankDeposit>>> {
    let page = BankDeposit::query()
        .filter(BankDeposit::user_id.eq(user.id))
        .order_by(BankDeposit::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(page))
}

pub async fn show_deposit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let deposit = BankDeposit::find_or_fail(id).await?;
    if deposit.user_id != user.id {
        return Err(laravel::abort(403));
    }
    Ok(Json(json!({ "deposit": deposit })))
}

pub async fn download_deposit_receipt(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<FileResponse> {
    let deposit = BankDeposit::find_or_fail(id).await?;
    if deposit.user_id != user.id {
        return Err(laravel::abort(403));
    }
    storage::disk(&deposit.receipt_disk)?.download(&deposit.receipt_path)
}

pub async fn store_deposit(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<SubmitDepositInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let deposit = deposits::submit_deposit(
        &user,
        form.amount_minor,
        form.sender_bank_name,
        form.sender_account_name,
        form.transfer_reference,
        form.receipt,
        ctx,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "deposit": deposit }))))
}

pub async fn list_transfers(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Paginator<Transfer>>> {
    let page = Transfer::query()
        .filter(Transfer::sender_user_id.eq(user.id) | Transfer::recipient_user_id.eq(user.id))
        .order_by(Transfer::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(page))
}

pub async fn quote_transfer(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<TransferQuoteInput>,
) -> laravel::Result<Json<Value>> {
    let quote = transfers::quote_transfer(&user, &form.recipient, form.amount_minor).await?;
    Ok(Json(json!({ "quote": quote })))
}

pub async fn store_transfer(
    Authenticated(mut user): Authenticated<User>,
    input: ValidRequest<ExecuteTransferInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let idem_key = extract_idempotency_key(&request, form.idempotency_key)?;

    let transfer = transfers::execute_transfer(
        &mut user,
        &form.recipient,
        form.amount_minor,
        &form.pin,
        idem_key,
        form.expected_rate,
        form.note,
        ctx,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "transfer": transfer }))))
}

pub async fn list_withdrawals(
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Json<Paginator<WithdrawalRequest>>> {
    let page = WithdrawalRequest::query()
        .filter(WithdrawalRequest::user_id.eq(user.id))
        .order_by(WithdrawalRequest::id.desc())
        .paginate(25)
        .await?;

    Ok(Json(page))
}

pub async fn show_withdrawal(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let req = WithdrawalRequest::find_or_fail(id).await?;
    if req.user_id != user.id {
        return Err(laravel::abort(403));
    }
    Ok(Json(json!({ "withdrawal": req })))
}

pub async fn store_withdrawal(
    Authenticated(mut user): Authenticated<User>,
    input: ValidRequest<RequestWithdrawalInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let idem_key = extract_idempotency_key(&request, form.idempotency_key)?;

    let inline_bank = match (form.bank_name, form.account_holder_name, form.account_number) {
        (Some(bank_name), Some(account_holder_name), Some(account_number)) => Some(BankDetailsInput {
            bank_name,
            account_holder_name,
            account_number,
            iban: form.iban,
        }),
        _ => None,
    };

    let withdrawal = withdrawals::request_withdrawal(
        &mut user,
        form.amount_minor,
        form.bank_account_id,
        inline_bank,
        &form.pin,
        idem_key,
        ctx,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "withdrawal": withdrawal }))))
}

pub async fn cancel_withdrawal(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let ctx = RequestContext::from_request(&request);
    let withdrawal = withdrawals::cancel_withdrawal(&user, id, ctx).await?;
    Ok(Json(json!({ "withdrawal": withdrawal })))
}
