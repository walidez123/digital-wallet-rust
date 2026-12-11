use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde_json::json;

use crate::modules::identity::actions::RequestContext;
use crate::modules::identity::models::User;
use crate::modules::ledger::fx;
use crate::modules::notifications::service::{self as notif_service, NotifyPayload};
use crate::modules::social::chat;
use crate::modules::social::events::ChatMessageBroadcast;
use crate::modules::social::friends;
use crate::modules::social::models::{Conversation, Message, MessageKind, PaymentRequest, PaymentRequestStatus};
use crate::modules::wallet::models::Transfer;
use crate::modules::wallet::transfers;
use crate::shared::DomainError;

pub async fn create_payment_request(
    requester: &User,
    conversation_id: i64,
    amount_minor: i64,
    note: Option<String>,
    expires_in_hours: Option<i64>,
) -> laravel::Result<(PaymentRequest, Message)> {
    if amount_minor <= 0 {
        return Err(DomainError::InvalidStateTransition {
            message: "Payment request amount must be greater than zero.".to_owned(),
        }
        .into());
    }

    let (mut conv, payer_id) = chat::require_participant(conversation_id, requester.id).await?;
    if !friends::are_accepted_friends(requester.id, payer_id).await? {
        return Err(DomainError::InvalidStateTransition {
            message: "Payment requests are only allowed between accepted friends.".to_owned(),
        }
        .into());
    }

    let clean_note = note.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());

    let currency = fx::get_active_currency(&requester.default_currency).await?.code;
    let now_dt = laravel::now();
    let now = now_dt.timestamp();
    let expires_at = expires_in_hours
        .filter(|&h| h > 0)
        .map(|h| now_dt.plus(h.hours()).timestamp());

    let requester_id = requester.id;
    let body_text = match &clean_note {
        Some(n) => format!("Requested {} {} ({})", amount_minor, currency, n),
        None => format!("Requested {} {}", amount_minor, currency),
    };

    let (pr, msg) = db::transaction(async move |_| {
        let pr = create!(PaymentRequest {
            conversation_id: conv.id,
            requester_user_id: requester_id,
            payer_user_id: payer_id,
            currency: &currency,
            amount_minor: amount_minor,
            note: clean_note.clone(),
            status: PaymentRequestStatus::Pending,
            expires_at: expires_at,
        })
        .await?;

        let msg = create!(Message {
            conversation_id: conv.id,
            sender_user_id: requester_id,
            kind: MessageKind::PaymentRequest,
            body: &body_text,
            payment_request_id: Some(pr.id),
        })
        .await?;

        update!(conv {
            last_message_at: Some(now),
        })
        .await?;

        Ok((pr, msg))
    })
    .await?;

    ChatMessageBroadcast {
        conversation_id: msg.conversation_id,
        message_id: msg.id,
        sender_user_id: msg.sender_user_id,
        kind: msg.kind,
        body: msg.body.clone(),
        payment_request_id: msg.payment_request_id,
    }
    .dispatch()
    .await?;

    notif_service::notify_best_effort(NotifyPayload {
        user_id: payer_id,
        kind: "payment_request_received",
        title: "New Payment Request".to_owned(),
        body: format!(
            "@{} requested {} {} in chat.",
            requester.username, pr.amount_minor, pr.currency
        ),
        data: Some(json!({
            "payment_request_id": pr.id,
            "conversation_id": pr.conversation_id,
            "amount_minor": pr.amount_minor,
            "currency": pr.currency,
        })),
        send_email: false,
    })
    .await;

    Ok((pr, msg))
}

pub async fn list_payment_requests(user_id: i64) -> laravel::Result<Paginator<PaymentRequest>> {
    PaymentRequest::query()
        .filter(PaymentRequest::requester_user_id.eq(user_id) | PaymentRequest::payer_user_id.eq(user_id))
        .order_by(PaymentRequest::id.desc())
        .paginate(25)
        .await
}

pub async fn pay_payment_request(
    payer: &mut User,
    request_id: i64,
    pin: &str,
    idempotency_key: String,
    expected_rate: Option<Decimal>,
    ctx: RequestContext,
) -> laravel::Result<(PaymentRequest, Transfer)> {
    let mut pr = PaymentRequest::find_or_fail(request_id).await?;
    if pr.payer_user_id != payer.id {
        return Err(laravel::abort(403));
    }
    if pr.status != PaymentRequestStatus::Pending {
        return Err(DomainError::InvalidStateTransition {
            message: "Only pending payment requests can be paid.".to_owned(),
        }
        .into());
    }

    let now = laravel::now().timestamp();
    if pr.expires_at.is_some_and(|exp| exp < now) {
        update!(pr {
            status: PaymentRequestStatus::Expired,
            responded_at: Some(now),
        })
        .await?;
        return Err(DomainError::InvalidStateTransition {
            message: "Payment request has expired.".to_owned(),
        }
        .into());
    }

    let requester = User::find_or_fail(pr.requester_user_id).await?;
    let send_amount_minor = if pr.currency == payer.default_currency {
        pr.amount_minor
    } else {
        let req_cur = fx::get_active_currency(&pr.currency).await?;
        let payer_cur = fx::get_active_currency(&payer.default_currency).await?;
        let (rate, _) = fx::resolve_rate(&req_cur.code, &payer_cur.code).await?;
        fx::convert_minor_exact(
            pr.amount_minor,
            &rate,
            req_cur.minor_unit_digits,
            payer_cur.minor_unit_digits,
        )?
    };

    let transfer = transfers::execute_transfer(
        payer,
        &requester.username,
        send_amount_minor,
        pin,
        format!("payreq:{request_id}:{idempotency_key}"),
        expected_rate,
        pr.note.clone(),
        ctx,
    )
    .await?;

    let payer_id = payer.id;
    let transfer_id = transfer.id;
    let body_text = format!(
        "Paid {} {} (transfer #{})",
        transfer.amount_minor, transfer.sender_currency, transfer.id
    );

    let (updated_pr, msg) = db::transaction(async move |_| {
        let mut locked_pr = db::query!("SELECT * FROM payment_requests WHERE id = {request_id} FOR UPDATE")
            .select_as::<PaymentRequest>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if locked_pr.status != PaymentRequestStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Payment request is no longer pending.".to_owned(),
            }
            .into());
        }

        let paid_ts = laravel::now().timestamp();
        update!(locked_pr {
            status: PaymentRequestStatus::Paid,
            transfer_id: Some(transfer_id),
            paid_at: Some(paid_ts),
            responded_at: Some(paid_ts),
        })
        .await?;

        let msg = create!(Message {
            conversation_id: locked_pr.conversation_id,
            sender_user_id: payer_id,
            kind: MessageKind::PaymentCompleted,
            body: &body_text,
            payment_request_id: Some(locked_pr.id),
        })
        .await?;

        let mut conv = Conversation::find_or_fail(locked_pr.conversation_id).await?;
        update!(conv {
            last_message_at: Some(paid_ts),
        })
        .await?;

        Ok((locked_pr, msg))
    })
    .await?;

    ChatMessageBroadcast {
        conversation_id: msg.conversation_id,
        message_id: msg.id,
        sender_user_id: msg.sender_user_id,
        kind: msg.kind,
        body: msg.body.clone(),
        payment_request_id: msg.payment_request_id,
    }
    .dispatch()
    .await?;

    notif_service::notify_best_effort(NotifyPayload {
        user_id: requester.id,
        kind: "payment_request_paid",
        title: "Payment Request Paid".to_owned(),
        body: format!(
            "@{} paid your payment request ({} {}).",
            payer.username, transfer.recipient_amount_minor, transfer.recipient_currency
        ),
        data: Some(json!({
            "payment_request_id": updated_pr.id,
            "transfer_id": transfer.id,
        })),
        send_email: false,
    })
    .await;

    Ok((updated_pr, transfer))
}

pub async fn decline_payment_request(payer: &User, request_id: i64) -> laravel::Result<PaymentRequest> {
    let mut pr = PaymentRequest::find_or_fail(request_id).await?;
    if pr.payer_user_id != payer.id {
        return Err(laravel::abort(403));
    }
    if pr.status != PaymentRequestStatus::Pending {
        return Err(DomainError::InvalidStateTransition {
            message: "Only pending payment requests can be declined.".to_owned(),
        }
        .into());
    }

    let now = laravel::now().timestamp();
    update!(pr {
        status: PaymentRequestStatus::Declined,
        responded_at: Some(now),
    })
    .await?;

    notif_service::notify_best_effort(NotifyPayload {
        user_id: pr.requester_user_id,
        kind: "payment_request_declined",
        title: "Payment Request Declined".to_owned(),
        body: format!("@{} declined your payment request.", payer.username),
        data: Some(json!({ "payment_request_id": pr.id })),
        send_email: false,
    })
    .await;

    Ok(pr)
}

pub async fn cancel_payment_request(requester: &User, request_id: i64) -> laravel::Result<PaymentRequest> {
    let mut pr = PaymentRequest::find_or_fail(request_id).await?;
    if pr.requester_user_id != requester.id {
        return Err(laravel::abort(403));
    }
    if pr.status != PaymentRequestStatus::Pending {
        return Err(DomainError::InvalidStateTransition {
            message: "Only pending payment requests can be cancelled.".to_owned(),
        }
        .into());
    }

    let now = laravel::now().timestamp();
    update!(pr {
        status: PaymentRequestStatus::Cancelled,
        responded_at: Some(now),
    })
    .await?;

    Ok(pr)
}
