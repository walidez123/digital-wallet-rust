use laravel::db::{self, values};
use laravel::mail;
use laravel::model::{create, update};
use serde_json::Value;
use tracing::warn;

use crate::modules::identity::models::User;
use crate::modules::notifications::events::UserNotificationCreated;
use crate::modules::notifications::mail::NotificationAlertMail;
use crate::modules::notifications::models::UserNotification;

#[derive(Clone, Debug)]
pub struct NotifyPayload {
    pub user_id: i64,
    pub kind: &'static str,
    pub title: String,
    pub body: String,
    pub data: Option<Value>,
    pub send_email: bool,
}

pub async fn notify(payload: NotifyPayload) -> laravel::Result<UserNotification> {
    let record = create!(UserNotification {
        user_id: payload.user_id,
        kind: payload.kind,
        title: &payload.title,
        body: &payload.body,
        data_json: payload.data.clone(),
    })
    .await?;

    UserNotificationCreated {
        id: record.id,
        user_id: record.user_id,
        kind: record.kind.clone(),
        title: record.title.clone(),
        body: record.body.clone(),
        data: record.data_json.clone(),
    }
    .dispatch()
    .await?;

    if payload.send_email
        && let Some(user) = User::find(record.user_id).await?
        && !user.is_deactivated()
    {
        mail::to(&user)
            .queue(NotificationAlertMail {
                name: user.name.clone(),
                title: record.title.clone(),
                body: record.body.clone(),
            })
            .await?;
    }

    Ok(record)
}

pub async fn notify_best_effort(payload: NotifyPayload) {
    let user_id = payload.user_id;
    let kind = payload.kind;
    if let Err(err) = notify(payload).await {
        warn!(user_id, kind, error = %err, "Best-effort notification delivery failed");
    }
}

pub async fn unread_count(user_id: i64) -> laravel::Result<i64> {
    let count: i64 = db::query!(
        "SELECT COUNT(*)::BIGINT
         FROM user_notifications
         WHERE user_id = {user_id} AND read_at IS NULL"
    )
    .select_as::<i64>()
    .await?
    .into_iter()
    .next()
    .unwrap_or(0);

    Ok(count)
}

pub async fn mark_read(user_id: i64, notification_id: i64) -> laravel::Result<UserNotification> {
    let mut item = UserNotification::find_or_fail(notification_id).await?;
    if item.user_id != user_id {
        return Err(laravel::abort(403));
    }

    if item.read_at.is_none() {
        let now = laravel::now().timestamp();
        update!(item { read_at: Some(now) }).await?;
    }

    Ok(item)
}

pub async fn mark_all_read(user_id: i64) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    db::table("user_notifications")
        .filter(db::col("user_id").eq(user_id) & db::col("read_at").is_null())
        .update(values! { read_at: now })
        .await?;
    Ok(())
}
