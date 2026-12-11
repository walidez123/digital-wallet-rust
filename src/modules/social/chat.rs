use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use serde::Serialize;
use serde_json::json;

use crate::modules::identity::models::User;
use crate::modules::notifications::service::{self as notif_service, NotifyPayload};
use crate::modules::social::events::ChatMessageBroadcast;
use crate::modules::social::friends::{self, PeerSummary};
use crate::modules::social::models::{Conversation, Message, MessageKind};
use crate::shared::DomainError;

#[derive(Clone, Debug, Serialize)]
pub struct ConversationView {
    pub conversation: Conversation,
    pub peer: PeerSummary,
    pub unread_count: i64,
}

pub async fn ensure_conversation_in_tx(a: i64, b: i64) -> laravel::Result<Conversation> {
    let (low, high) = friends::canonical_pair(a, b);
    db::query!(
        "INSERT INTO conversations (user_low_id, user_high_id, created_at, updated_at)
         VALUES ({low}, {high}, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
         ON CONFLICT (user_low_id, user_high_id) DO NOTHING"
    )
    .statement()
    .await?;

    Conversation::query()
        .filter(Conversation::user_low_id.eq(low) & Conversation::user_high_id.eq(high))
        .first()
        .await?
        .ok_or_else(|| {
            DomainError::InvalidStateTransition {
                message: "Failed to provision conversation.".to_owned(),
            }
            .into()
        })
}

pub async fn require_participant(conversation_id: i64, user_id: i64) -> laravel::Result<(Conversation, i64)> {
    let conv = Conversation::find_or_fail(conversation_id).await?;
    if conv.user_low_id == user_id {
        Ok((conv.clone(), conv.user_high_id))
    } else if conv.user_high_id == user_id {
        Ok((conv.clone(), conv.user_low_id))
    } else {
        Err(laravel::abort(403))
    }
}

pub async fn list_conversations(user_id: i64) -> laravel::Result<Vec<ConversationView>> {
    let convs = Conversation::query()
        .filter(Conversation::user_low_id.eq(user_id) | Conversation::user_high_id.eq(user_id))
        .order_by(Conversation::last_message_at.desc())
        .order_by(Conversation::id.desc())
        .get()
        .await?;

    let mut views = Vec::with_capacity(convs.len());
    for conv in convs {
        let peer_id = if conv.user_low_id == user_id {
            conv.user_high_id
        } else {
            conv.user_low_id
        };
        let peer_user = User::find_or_fail(peer_id).await?;
        let conv_id = conv.id;
        let unread_count: i64 = db::query!(
            "SELECT COUNT(*)::BIGINT
             FROM messages
             WHERE conversation_id = {conv_id}
               AND sender_user_id <> {user_id}
               AND read_at IS NULL"
        )
        .select_as::<i64>()
        .await?
        .into_iter()
        .next()
        .unwrap_or(0);

        views.push(ConversationView {
            conversation: conv,
            peer: PeerSummary {
                id: peer_user.id,
                name: peer_user.name,
                username: peer_user.username,
                default_currency: peer_user.default_currency,
            },
            unread_count,
        });
    }

    Ok(views)
}

pub async fn list_messages(user: &User, conversation_id: i64) -> laravel::Result<Paginator<Message>> {
    let (_, _) = require_participant(conversation_id, user.id).await?;

    Message::query()
        .filter(Message::conversation_id.eq(conversation_id))
        .order_by(Message::id.desc())
        .paginate(50)
        .await
}

pub async fn send_message(user: &User, conversation_id: i64, body: String) -> laravel::Result<Message> {
    let clean_body = body.trim().to_owned();
    if clean_body.is_empty() {
        return Err(DomainError::InvalidStateTransition {
            message: "Message body cannot be empty.".to_owned(),
        }
        .into());
    }

    let (mut conv, peer_id) = require_participant(conversation_id, user.id).await?;
    if !friends::are_accepted_friends(user.id, peer_id).await? {
        return Err(DomainError::InvalidStateTransition {
            message: "You can only chat with accepted friends.".to_owned(),
        }
        .into());
    }

    let user_id = user.id;
    let conv_id = conv.id;

    let msg = db::transaction(async move |_| {
        let msg = create!(Message {
            conversation_id: conv_id,
            sender_user_id: user_id,
            kind: MessageKind::Text,
            body: &clean_body,
            payment_request_id: None::<i64>,
        })
        .await?;

        let now = laravel::now().timestamp();
        update!(conv {
            last_message_at: Some(now),
        })
        .await?;

        Ok(msg)
    })
    .await?;

    ChatMessageBroadcast {
        conversation_id: msg.conversation_id,
        message_id: msg.id,
        sender_user_id: msg.sender_user_id,
        kind: msg.kind,
        body: msg.body.clone(),
        payment_request_id: None,
    }
    .dispatch()
    .await?;

    notif_service::notify_best_effort(NotifyPayload {
        user_id: peer_id,
        kind: "chat_message_received",
        title: format!("New message from @{}", user.username),
        body: msg.body.clone(),
        data: Some(json!({
            "conversation_id": msg.conversation_id,
            "message_id": msg.id,
            "sender_user_id": user.id,
        })),
        send_email: false,
    })
    .await;

    Ok(msg)
}

pub async fn mark_conversation_read(user: &User, conversation_id: i64) -> laravel::Result<()> {
    let (_, _) = require_participant(conversation_id, user.id).await?;
    let now = laravel::now().timestamp();

    db::table("messages")
        .filter(
            db::col("conversation_id").eq(conversation_id)
                & db::col("sender_user_id").ne(user.id)
                & db::col("read_at").is_null(),
        )
        .update(values! { read_at: now })
        .await?;

    Ok(())
}
