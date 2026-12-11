use laravel::http::UploadedFile;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::support::actions;
use crate::modules::support::models::{SupportTicket, SupportTicketMessage, TicketCategory, TicketPriority};

#[laravel::input]
#[validate(authenticated)]
pub struct CreateTicketInput {
    #[validate(required, max_length(160))]
    pub subject: String,
    #[validate(required)]
    pub category: TicketCategory,
    pub priority: Option<TicketPriority>,
    #[validate(required, max_length(5000))]
    pub body: String,
    #[validate(mimes("png", "jpg", "jpeg", "webp", "pdf"), max_kilobytes(5120))]
    pub attachment: Option<UploadedFile>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ReplyTicketInput {
    #[validate(required, max_length(5000))]
    pub body: String,
    #[validate(mimes("png", "jpg", "jpeg", "webp", "pdf"), max_kilobytes(5120))]
    pub attachment: Option<UploadedFile>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Paginator<SupportTicket>>> {
    let page = actions::list_user_tickets(user.id).await?;
    Ok(Json(page))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<CreateTicketInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let detail = actions::create_ticket(
        &user,
        form.subject,
        form.category,
        form.priority.unwrap_or(TicketPriority::Normal),
        form.body,
        form.attachment,
        ctx,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "ticket": detail }))))
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Json<Value>> {
    let detail = actions::show_user_ticket(&user, id).await?;
    Ok(Json(json!({ "ticket": detail })))
}

pub async fn reply(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    input: ValidRequest<ReplyTicketInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (form, request) = input.into_parts();
    let ctx = RequestContext::from_request(&request);

    let msg = actions::reply_user_ticket(&user, id, form.body, form.attachment, ctx).await?;
    Ok((StatusCode::CREATED, Json(json!({ "message": msg }))))
}

pub async fn close(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let ctx = RequestContext::from_request(&request);
    let ticket = actions::close_user_ticket(&user, id, ctx).await?;
    Ok(Json(json!({ "ticket": ticket })))
}

pub async fn download_attachment(
    Authenticated(user): Authenticated<User>,
    Params(message_id): Params<i64>,
) -> laravel::Result<FileResponse> {
    let msg = SupportTicketMessage::find_or_fail(message_id).await?;
    let ticket = SupportTicket::find_or_fail(msg.support_ticket_id).await?;

    if ticket.user_id != user.id || msg.is_internal_note {
        return Err(laravel::abort(403));
    }

    let (Some(disk), Some(path)) = (msg.attachment_disk, msg.attachment_path) else {
        return Err(laravel::abort(404));
    };

    storage::disk(&disk)?.download(&path)
}
