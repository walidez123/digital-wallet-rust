use laravel::http::NoContent;
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::social::chat;
use crate::modules::social::friends;
use crate::modules::social::models::PaymentRequest;
use crate::modules::social::payment_requests;
use crate::shared::DomainError;

#[laravel::input]
#[validate(authenticated)]
pub struct FriendRequestInput {
    #[validate(required, max_length(120))]
    pub identifier: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SendMessageInput {
    #[validate(required, max_length(2000))]
    pub body: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreatePaymentRequestInput {
    #[validate(required, min_value(1))]
    pub amount_minor: i64,
    #[validate(max_length(280))]
    pub note: Option<String>,
    pub expires_in_hours: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct PayPaymentRequestInput {
    #[validate(required, min_length(4), max_length(6))]
    pub pin: String,
    #[validate(max_length(128))]
    pub idempotency_key: Option<String>,
    pub expected_rate: Option<Decimal>,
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

pub async fn list_friends(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let items = friends::list_friends(user.id).await?;
    Ok(Json(json!({ "friends": items })))
}

pub async fn list_friend_requests(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let (incoming, outgoing) = friends::list_friend_requests(user.id).await?;
    Ok(Json(json!({
        "incoming": incoming,
        "outgoing": outgoing,
    })))
}

pub async fn send_friend_request(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<FriendRequestInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let friendship = friends::send_friend_request(&user, &form.identifier).await?;
    Ok((StatusCode::CREATED, Json(json!({ "friendship": friendship }))))
}

pub async fn accept_friend_request(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let (friendship, conversation) = friends::accept_friend_request(&user, id).await?;
    Ok(Json(json!({
        "friendship": friendship,
        "conversation": conversation,
    })))
}

pub async fn decline_friend_request(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let friendship = friends::decline_friend_request(&user, id).await?;
    Ok(Json(json!({ "friendship": friendship })))
}

pub async fn remove_friend(
    Authenticated(user): Authenticated<User>,
    Params(peer_id): Params<i64>,
) -> laravel::Result<NoContent> {
    friends::remove_friend(&user, peer_id).await?;
    Ok(NoContent)
}

pub async fn block_user(
    Authenticated(user): Authenticated<User>,
    Params(target_id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let record = friends::block_user(&user, target_id).await?;
    Ok(Json(json!({ "friendship": record })))
}

pub async fn unblock_user(
    Authenticated(user): Authenticated<User>,
    Params(target_id): Params<i64>,
) -> laravel::Result<NoContent> {
    friends::unblock_user(&user, target_id).await?;
    Ok(NoContent)
}

pub async fn list_conversations(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let items = chat::list_conversations(user.id).await?;
    Ok(Json(json!({ "conversations": items })))
}

pub async fn list_messages(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Paginator<crate::modules::social::models::Message>>> {
    let messages = chat::list_messages(&user, id).await?;
    Ok(Json(messages))
}

pub async fn send_message(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<SendMessageInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let message = chat::send_message(&user, id, form.body).await?;
    Ok((StatusCode::CREATED, Json(json!({ "message": message }))))
}

pub async fn mark_conversation_read(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<NoContent> {
    chat::mark_conversation_read(&user, id).await?;
    Ok(NoContent)
}

pub async fn create_payment_request(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<CreatePaymentRequestInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (pr, msg) =
        payment_requests::create_payment_request(&user, id, form.amount_minor, form.note, form.expires_in_hours)
            .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "payment_request": pr,
            "message": msg,
        })),
    ))
}

pub async fn list_payment_requests(
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Json<Paginator<PaymentRequest>>> {
    let page = payment_requests::list_payment_requests(user.id).await?;
    Ok(Json(page))
}

pub async fn pay_payment_request(
    Authenticated(mut user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<PayPaymentRequestInput>,
) -> laravel::Result<Json<Value>> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);
    let idem_key = extract_idempotency_key(&request, form.idempotency_key)?;

    let (pr, transfer) =
        payment_requests::pay_payment_request(&mut user, id, &form.pin, idem_key, form.expected_rate, ctx).await?;

    Ok(Json(json!({
        "payment_request": pr,
        "transfer": transfer,
    })))
}

pub async fn decline_payment_request(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let pr = payment_requests::decline_payment_request(&user, id).await?;
    Ok(Json(json!({ "payment_request": pr })))
}

pub async fn cancel_payment_request(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let pr = payment_requests::cancel_payment_request(&user, id).await?;
    Ok(Json(json!({ "payment_request": pr })))
}
