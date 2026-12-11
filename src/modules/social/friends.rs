use laravel::db;
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::json;

use crate::modules::identity::models::User;
use crate::modules::notifications::service::{self as notif_service, NotifyPayload};
use crate::modules::social::chat;
use crate::modules::social::models::{Conversation, Friendship, FriendshipStatus};
use crate::modules::wallet::transfers;
use crate::shared::DomainError;

#[derive(Clone, Debug, Serialize)]
pub struct PeerSummary {
    pub id: i64,
    pub name: String,
    pub username: String,
    pub default_currency: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FriendView {
    pub friendship_id: i64,
    pub conversation_id: Option<i64>,
    pub peer: PeerSummary,
}

#[derive(Clone, Debug, Serialize)]
pub struct FriendRequestView {
    pub friendship: Friendship,
    pub peer: PeerSummary,
}

pub fn canonical_pair(a: i64, b: i64) -> (i64, i64) {
    if a < b { (a, b) } else { (b, a) }
}

async fn peer_summary(user_id: i64) -> laravel::Result<PeerSummary> {
    let user = User::find_or_fail(user_id).await?;
    Ok(PeerSummary {
        id: user.id,
        name: user.name,
        username: user.username,
        default_currency: user.default_currency,
    })
}

pub async fn are_accepted_friends(a: i64, b: i64) -> laravel::Result<bool> {
    if a == b {
        return Ok(false);
    }
    let (low, high) = canonical_pair(a, b);
    Friendship::query()
        .filter(
            Friendship::user_low_id.eq(low)
                & Friendship::user_high_id.eq(high)
                & Friendship::status.eq(FriendshipStatus::Accepted),
        )
        .exists()
        .await
}

pub async fn send_friend_request(user: &User, identifier: &str) -> laravel::Result<Friendship> {
    let target = transfers::resolve_recipient(identifier).await?;
    if target.id == user.id {
        return Err(DomainError::SelfActionForbidden.into());
    }
    if target.is_deactivated() {
        return Err(DomainError::InvalidStateTransition {
            message: "Cannot send a friend request to a deactivated user.".to_owned(),
        }
        .into());
    }

    let (low, high) = canonical_pair(user.id, target.id);
    let existing = Friendship::query()
        .filter(Friendship::user_low_id.eq(low) & Friendship::user_high_id.eq(high))
        .first()
        .await?;

    let friendship = match existing {
        Some(mut row) => match row.status {
            FriendshipStatus::Accepted => {
                return Err(DomainError::InvalidStateTransition {
                    message: "You are already friends with this user.".to_owned(),
                }
                .into());
            }
            FriendshipStatus::Pending => {
                return Err(DomainError::InvalidStateTransition {
                    message: "A friend request between you and this user is already pending.".to_owned(),
                }
                .into());
            }
            FriendshipStatus::Blocked => {
                return Err(DomainError::InvalidStateTransition {
                    message: "Friend request cannot be sent because this relationship is blocked.".to_owned(),
                }
                .into());
            }
            FriendshipStatus::Declined => {
                update!(row {
                    requester_id: user.id,
                    status: FriendshipStatus::Pending,
                    responded_at: None::<laravel::time::Timestamp>,
                })
                .await?;
                row
            }
        },
        None => {
            create!(Friendship {
                user_low_id: low,
                user_high_id: high,
                requester_id: user.id,
                status: FriendshipStatus::Pending,
            })
            .await?
        }
    };

    notif_service::notify_best_effort(NotifyPayload {
        user_id: target.id,
        kind: "friend_request_received",
        title: "New Friend Request".to_owned(),
        body: format!("@{} sent you a friend request.", user.username),
        data: Some(json!({
            "friendship_id": friendship.id,
            "from_user_id": user.id,
            "from_username": user.username,
        })),
        send_email: false,
    })
    .await;

    Ok(friendship)
}

pub async fn list_friends(user_id: i64) -> laravel::Result<Vec<FriendView>> {
    let rows = Friendship::query()
        .filter(
            (Friendship::user_low_id.eq(user_id) | Friendship::user_high_id.eq(user_id))
                & Friendship::status.eq(FriendshipStatus::Accepted),
        )
        .order_by(Friendship::id.desc())
        .get()
        .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let peer_id = if row.user_low_id == user_id {
            row.user_high_id
        } else {
            row.user_low_id
        };
        let (low, high) = canonical_pair(user_id, peer_id);
        let conv = Conversation::query()
            .filter(Conversation::user_low_id.eq(low) & Conversation::user_high_id.eq(high))
            .first()
            .await?;

        out.push(FriendView {
            friendship_id: row.id,
            conversation_id: conv.map(|c| c.id),
            peer: peer_summary(peer_id).await?,
        });
    }

    Ok(out)
}

pub async fn list_friend_requests(user_id: i64) -> laravel::Result<(Vec<FriendRequestView>, Vec<FriendRequestView>)> {
    let rows = Friendship::query()
        .filter(
            (Friendship::user_low_id.eq(user_id) | Friendship::user_high_id.eq(user_id))
                & Friendship::status.eq(FriendshipStatus::Pending),
        )
        .order_by(Friendship::id.desc())
        .get()
        .await?;

    let mut incoming = Vec::new();
    let mut outgoing = Vec::new();

    for row in rows {
        let peer_id = if row.user_low_id == user_id {
            row.user_high_id
        } else {
            row.user_low_id
        };
        let view = FriendRequestView {
            peer: peer_summary(peer_id).await?,
            friendship: row.clone(),
        };
        if row.requester_id == user_id {
            outgoing.push(view);
        } else {
            incoming.push(view);
        }
    }

    Ok((incoming, outgoing))
}

pub async fn accept_friend_request(user: &User, friendship_id: i64) -> laravel::Result<(Friendship, Conversation)> {
    let user_id = user.id;

    let (accepted, conv) = db::transaction(async move |_| {
        let mut row = db::query!("SELECT * FROM friendships WHERE id = {friendship_id} FOR UPDATE")
            .select_as::<Friendship>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if row.user_low_id != user_id && row.user_high_id != user_id {
            return Err(laravel::abort(403));
        }

        if row.requester_id == user_id {
            return Err(DomainError::InvalidStateTransition {
                message: "You cannot accept your own friend request.".to_owned(),
            }
            .into());
        }

        if row.status != FriendshipStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Only pending friend requests can be accepted.".to_owned(),
            }
            .into());
        }

        let now = laravel::now().timestamp();
        update!(row {
            status: FriendshipStatus::Accepted,
            responded_at: Some(now),
        })
        .await?;

        let conversation = chat::ensure_conversation_in_tx(row.user_low_id, row.user_high_id).await?;
        Ok((row, conversation))
    })
    .await?;

    notif_service::notify_best_effort(NotifyPayload {
        user_id: accepted.requester_id,
        kind: "friend_request_accepted",
        title: "Friend Request Accepted".to_owned(),
        body: format!("@{} accepted your friend request.", user.username),
        data: Some(json!({
            "friendship_id": accepted.id,
            "conversation_id": conv.id,
            "friend_user_id": user.id,
            "friend_username": user.username,
        })),
        send_email: false,
    })
    .await;

    Ok((accepted, conv))
}

pub async fn decline_friend_request(user: &User, friendship_id: i64) -> laravel::Result<Friendship> {
    let user_id = user.id;

    db::transaction(async move |_| {
        let mut row = db::query!("SELECT * FROM friendships WHERE id = {friendship_id} FOR UPDATE")
            .select_as::<Friendship>()
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| laravel::abort(404))?;

        if row.user_low_id != user_id && row.user_high_id != user_id {
            return Err(laravel::abort(403));
        }

        if row.requester_id == user_id {
            return Err(DomainError::InvalidStateTransition {
                message: "Use decline only on incoming friend requests.".to_owned(),
            }
            .into());
        }

        if row.status != FriendshipStatus::Pending {
            return Err(DomainError::InvalidStateTransition {
                message: "Only pending friend requests can be declined.".to_owned(),
            }
            .into());
        }

        let now = laravel::now().timestamp();
        update!(row {
            status: FriendshipStatus::Declined,
            responded_at: Some(now),
        })
        .await?;

        Ok(row)
    })
    .await
}

pub async fn remove_friend(user: &User, peer_user_id: i64) -> laravel::Result<()> {
    if peer_user_id == user.id {
        return Err(DomainError::SelfActionForbidden.into());
    }
    let (low, high) = canonical_pair(user.id, peer_user_id);
    let row = Friendship::query()
        .filter(
            Friendship::user_low_id.eq(low)
                & Friendship::user_high_id.eq(high)
                & Friendship::status.eq(FriendshipStatus::Accepted),
        )
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    row.delete().await?;
    Ok(())
}

pub async fn block_user(user: &User, target_user_id: i64) -> laravel::Result<Friendship> {
    if target_user_id == user.id {
        return Err(DomainError::SelfActionForbidden.into());
    }
    let _ = User::find_or_fail(target_user_id).await?;
    let (low, high) = canonical_pair(user.id, target_user_id);
    let now = laravel::now().timestamp();

    if let Some(mut existing) = Friendship::query()
        .filter(Friendship::user_low_id.eq(low) & Friendship::user_high_id.eq(high))
        .first()
        .await?
    {
        update!(existing {
            status: FriendshipStatus::Blocked,
            blocked_by_user_id: Some(user.id),
            responded_at: Some(now),
        })
        .await?;
        Ok(existing)
    } else {
        create!(Friendship {
            user_low_id: low,
            user_high_id: high,
            requester_id: user.id,
            status: FriendshipStatus::Blocked,
            blocked_by_user_id: Some(user.id),
            responded_at: Some(now),
        })
        .await
    }
}

pub async fn unblock_user(user: &User, target_user_id: i64) -> laravel::Result<()> {
    if target_user_id == user.id {
        return Err(DomainError::SelfActionForbidden.into());
    }
    let (low, high) = canonical_pair(user.id, target_user_id);
    let existing = Friendship::query()
        .filter(
            Friendship::user_low_id.eq(low)
                & Friendship::user_high_id.eq(high)
                & Friendship::status.eq(FriendshipStatus::Blocked),
        )
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    if existing.blocked_by_user_id != Some(user.id) {
        return Err(laravel::abort(403));
    }

    existing.delete().await?;
    Ok(())
}
