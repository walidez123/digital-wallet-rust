use laravel::db;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use serde::Serialize;
use serde_json::json;

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::notifications::service::{self as notif_service, NotifyPayload};
use crate::modules::support::models::{
    SupportTicket, SupportTicketMessage, TicketCategory, TicketPriority, TicketStatus,
};
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

#[derive(Clone, Debug, Serialize)]
pub struct TicketDetail {
    pub ticket: SupportTicket,
    pub messages: Vec<SupportTicketMessage>,
}

async fn store_attachment(user_id: i64, file: UploadedFile) -> laravel::Result<(String, String, i64)> {
    let size_bytes = i64::try_from(file.size()).map_err(|_| DomainError::ArithmeticOverflow)?;
    if size_bytes <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Uploaded attachment cannot be empty.".to_owned(),
        }
        .into());
    }
    let mime = file.content_type().unwrap_or("application/octet-stream").to_owned();
    let dir = format!("users/{user_id}/tickets");
    let path = file.store(&dir).disk("attachments").await?;
    Ok((path, mime, size_bytes))
}

fn generate_ticket_number() -> String {
    let ts = laravel::now().timestamp().as_second();
    let uuid = laravel::str::uuid().to_string();
    let suffix: String = uuid.chars().filter(|c| c.is_ascii_alphanumeric()).take(6).collect();
    format!("TKT-{ts}-{}", suffix.to_uppercase())
}

#[allow(clippy::too_many_arguments)]
pub async fn create_ticket(
    user: &User,
    subject: String,
    category: TicketCategory,
    priority: TicketPriority,
    body: String,
    attachment: Option<UploadedFile>,
    ctx: RequestContext,
) -> laravel::Result<TicketDetail> {
    let clean_subject = subject.trim().to_owned();
    let clean_body = body.trim().to_owned();
    if clean_subject.is_empty() || clean_body.is_empty() {
        return Err(DomainError::InvalidStateTransition {
            message: "Ticket subject and body are required.".to_owned(),
        }
        .into());
    }

    let stored = match attachment {
        Some(file) => Some(store_attachment(user.id, file).await?),
        None => None,
    };

    let ticket_number = generate_ticket_number();
    let user_id = user.id;

    let (ticket, message) = db::transaction(async move |_| {
        let ticket = create!(SupportTicket {
            ticket_number: &ticket_number,
            user_id: user_id,
            subject: &clean_subject,
            category: category,
            priority: priority,
            status: TicketStatus::Open,
        })
        .await?;

        let (att_disk, att_path, att_mime, att_size) = match &stored {
            Some((path, mime, size)) => (
                Some("attachments".to_owned()),
                Some(path.clone()),
                Some(mime.clone()),
                Some(*size),
            ),
            None => (None, None, None, None),
        };

        let message = create!(SupportTicketMessage {
            support_ticket_id: ticket.id,
            sender_user_id: user_id,
            is_staff: false,
            is_internal_note: false,
            body: &clean_body,
            attachment_disk: att_disk,
            attachment_path: att_path,
            attachment_mime: att_mime,
            attachment_size_bytes: att_size,
        })
        .await?;

        Ok((ticket, message))
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "support.ticket.created".to_owned(),
        target_type: Some("support_ticket".to_owned()),
        target_id: Some(ticket.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "ticket_number": ticket.ticket_number,
            "category": ticket.category,
            "priority": ticket.priority,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(TicketDetail {
        ticket,
        messages: vec![message],
    })
}

pub async fn list_user_tickets(user_id: i64) -> laravel::Result<Paginator<SupportTicket>> {
    SupportTicket::query()
        .filter(SupportTicket::user_id.eq(user_id))
        .order_by(SupportTicket::id.desc())
        .paginate(25)
        .await
}

pub async fn show_user_ticket(user: &User, ticket_id: i64) -> laravel::Result<TicketDetail> {
    let ticket = SupportTicket::find_or_fail(ticket_id).await?;
    if ticket.user_id != user.id {
        return Err(laravel::abort(403));
    }

    let messages = SupportTicketMessage::query()
        .filter(
            SupportTicketMessage::support_ticket_id.eq(ticket.id) & SupportTicketMessage::is_internal_note.eq(false),
        )
        .order_by(SupportTicketMessage::id)
        .get()
        .await?;

    Ok(TicketDetail { ticket, messages })
}

pub async fn reply_user_ticket(
    user: &User,
    ticket_id: i64,
    body: String,
    attachment: Option<UploadedFile>,
    _ctx: RequestContext,
) -> laravel::Result<SupportTicketMessage> {
    let mut ticket = SupportTicket::find_or_fail(ticket_id).await?;
    if ticket.user_id != user.id {
        return Err(laravel::abort(403));
    }
    if ticket.status == TicketStatus::Closed {
        return Err(DomainError::InvalidStateTransition {
            message: "Closed support tickets cannot receive new replies.".to_owned(),
        }
        .into());
    }

    let clean_body = body.trim().to_owned();
    if clean_body.is_empty() {
        return Err(DomainError::InvalidStateTransition {
            message: "Reply body cannot be empty.".to_owned(),
        }
        .into());
    }

    let stored = match attachment {
        Some(file) => Some(store_attachment(user.id, file).await?),
        None => None,
    };
    let user_id = user.id;

    db::transaction(async move |_| {
        let (att_disk, att_path, att_mime, att_size) = match &stored {
            Some((path, mime, size)) => (
                Some("attachments".to_owned()),
                Some(path.clone()),
                Some(mime.clone()),
                Some(*size),
            ),
            None => (None, None, None, None),
        };

        let msg = create!(SupportTicketMessage {
            support_ticket_id: ticket.id,
            sender_user_id: user_id,
            is_staff: false,
            is_internal_note: false,
            body: &clean_body,
            attachment_disk: att_disk,
            attachment_path: att_path,
            attachment_mime: att_mime,
            attachment_size_bytes: att_size,
        })
        .await?;

        if matches!(ticket.status, TicketStatus::WaitingOnUser | TicketStatus::Resolved) {
            update!(ticket {
                status: TicketStatus::Open,
            })
            .await?;
        }

        Ok(msg)
    })
    .await
}

pub async fn close_user_ticket(user: &User, ticket_id: i64, ctx: RequestContext) -> laravel::Result<SupportTicket> {
    let mut ticket = SupportTicket::find_or_fail(ticket_id).await?;
    if ticket.user_id != user.id {
        return Err(laravel::abort(403));
    }
    if ticket.status == TicketStatus::Closed {
        return Ok(ticket);
    }

    let now = laravel::now().timestamp();
    update!(ticket {
        status: TicketStatus::Closed,
        closed_at: Some(now),
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "support.ticket.closed_by_user".to_owned(),
        target_type: Some("support_ticket".to_owned()),
        target_id: Some(ticket.id.to_string()),
        before_json: None,
        after_json: Some(json!({ "status": "closed" })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(ticket)
}

pub async fn list_admin_tickets(
    status_filter: Option<TicketStatus>,
    priority_filter: Option<TicketPriority>,
) -> laravel::Result<Paginator<SupportTicket>> {
    match (status_filter, priority_filter) {
        (Some(status), Some(priority)) => {
            SupportTicket::query()
                .filter(SupportTicket::status.eq(status) & SupportTicket::priority.eq(priority))
                .order_by(SupportTicket::id.desc())
                .paginate(25)
                .await
        }
        (Some(status), None) => {
            SupportTicket::query()
                .filter(SupportTicket::status.eq(status))
                .order_by(SupportTicket::id.desc())
                .paginate(25)
                .await
        }
        (None, Some(priority)) => {
            SupportTicket::query()
                .filter(SupportTicket::priority.eq(priority))
                .order_by(SupportTicket::id.desc())
                .paginate(25)
                .await
        }
        (None, None) => {
            SupportTicket::query()
                .order_by(SupportTicket::id.desc())
                .paginate(25)
                .await
        }
    }
}

pub async fn show_admin_ticket(ticket_id: i64) -> laravel::Result<TicketDetail> {
    let ticket = SupportTicket::find_or_fail(ticket_id).await?;
    let messages = SupportTicketMessage::query()
        .filter(SupportTicketMessage::support_ticket_id.eq(ticket.id))
        .order_by(SupportTicketMessage::id)
        .get()
        .await?;

    Ok(TicketDetail { ticket, messages })
}

#[allow(clippy::too_many_arguments)]
pub async fn reply_admin_ticket(
    staff: &User,
    ticket_id: i64,
    body: String,
    is_internal_note: bool,
    attachment: Option<UploadedFile>,
    ctx: RequestContext,
) -> laravel::Result<(SupportTicket, SupportTicketMessage)> {
    let mut ticket = SupportTicket::find_or_fail(ticket_id).await?;
    let clean_body = body.trim().to_owned();
    if clean_body.is_empty() {
        return Err(DomainError::InvalidStateTransition {
            message: "Reply body cannot be empty.".to_owned(),
        }
        .into());
    }

    let stored = match attachment {
        Some(file) => Some(store_attachment(staff.id, file).await?),
        None => None,
    };
    let staff_id = staff.id;

    let (updated_ticket, msg) = db::transaction(async move |_| {
        let (att_disk, att_path, att_mime, att_size) = match &stored {
            Some((path, mime, size)) => (
                Some("attachments".to_owned()),
                Some(path.clone()),
                Some(mime.clone()),
                Some(*size),
            ),
            None => (None, None, None, None),
        };

        let msg = create!(SupportTicketMessage {
            support_ticket_id: ticket.id,
            sender_user_id: staff_id,
            is_staff: true,
            is_internal_note: is_internal_note,
            body: &clean_body,
            attachment_disk: att_disk,
            attachment_path: att_path,
            attachment_mime: att_mime,
            attachment_size_bytes: att_size,
        })
        .await?;

        if !is_internal_note && matches!(ticket.status, TicketStatus::Open | TicketStatus::InProgress) {
            update!(ticket {
                status: TicketStatus::WaitingOnUser,
                assigned_to_user_id: ticket.assigned_to_user_id.or(Some(staff_id)),
            })
            .await?;
        }

        Ok((ticket, msg))
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(staff.id),
        action: if is_internal_note {
            "admin.support.internal_note_added".to_owned()
        } else {
            "admin.support.replied".to_owned()
        },
        target_type: Some("support_ticket".to_owned()),
        target_id: Some(updated_ticket.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "message_id": msg.id,
            "status": updated_ticket.status,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    if !is_internal_note {
        notif_service::notify_best_effort(NotifyPayload {
            user_id: updated_ticket.user_id,
            kind: "support_ticket_replied",
            title: format!("Support Reply ({})", updated_ticket.ticket_number),
            body: msg.body.clone(),
            data: Some(json!({
                "support_ticket_id": updated_ticket.id,
                "ticket_number": updated_ticket.ticket_number,
                "message_id": msg.id,
            })),
            send_email: true,
        })
        .await;
    }

    Ok((updated_ticket, msg))
}

pub async fn update_admin_ticket(
    staff: &User,
    ticket_id: i64,
    status: Option<TicketStatus>,
    priority: Option<TicketPriority>,
    assigned_to_user_id: Option<i64>,
    ctx: RequestContext,
) -> laravel::Result<SupportTicket> {
    let mut ticket = SupportTicket::find_or_fail(ticket_id).await?;
    let prev_status = ticket.status;
    let before_json = serde_json::to_value(&ticket)?;

    if let Some(assignee_id) = assigned_to_user_id {
        let _ = User::find_or_fail(assignee_id).await?;
    }

    let next_status = status.unwrap_or(ticket.status);
    let next_priority = priority.unwrap_or(ticket.priority);
    let next_assignee = assigned_to_user_id.or(ticket.assigned_to_user_id);
    let closed_at = if next_status == TicketStatus::Closed {
        ticket.closed_at.or_else(|| Some(laravel::now().timestamp()))
    } else {
        None
    };

    update!(ticket {
        status: next_status,
        priority: next_priority,
        assigned_to_user_id: next_assignee,
        closed_at: closed_at,
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(staff.id),
        action: "admin.support.ticket_updated".to_owned(),
        target_type: Some("support_ticket".to_owned()),
        target_id: Some(ticket.id.to_string()),
        before_json: Some(before_json),
        after_json: Some(serde_json::to_value(&ticket)?),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    if next_status != prev_status {
        let status_val = serde_json::to_value(next_status)?;
        let status_label = status_val.as_str().unwrap_or("updated");
        notif_service::notify_best_effort(NotifyPayload {
            user_id: ticket.user_id,
            kind: "support_ticket_status_changed",
            title: format!("Ticket {} Updated", ticket.ticket_number),
            body: format!(
                "Your support ticket '{}' status is now {}.",
                ticket.subject, status_label
            ),
            data: Some(json!({
                "support_ticket_id": ticket.id,
                "ticket_number": ticket.ticket_number,
                "status": next_status,
            })),
            send_email: false,
        })
        .await;
    }

    Ok(ticket)
}
