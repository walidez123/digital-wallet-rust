use laravel::prelude::*;
use serde_json::{Value, json};

use crate::modules::identity::models::User;
use crate::modules::notifications::models::UserNotification;
use crate::modules::notifications::service;

#[laravel::query]
pub struct NotificationsQuery {
    #[default = false]
    pub unread_only: bool,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<NotificationsQuery>,
) -> laravel::Result<Json<Value>> {
    let page = if query.unread_only {
        UserNotification::query()
            .filter(UserNotification::user_id.eq(user.id) & UserNotification::read_at.is_null())
            .order_by(UserNotification::id.desc())
            .paginate(25)
            .await?
    } else {
        UserNotification::query()
            .filter(UserNotification::user_id.eq(user.id))
            .order_by(UserNotification::id.desc())
            .paginate(25)
            .await?
    };

    let unread = service::unread_count(user.id).await?;

    Ok(Json(json!({
        "unread_count": unread,
        "notifications": page,
    })))
}

pub async fn mark_read(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let item = service::mark_read(user.id, id).await?;
    Ok(Json(json!({ "notification": item })))
}

pub async fn mark_all_read(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    service::mark_all_read(user.id).await?;
    Ok(Json(json!({ "unread_count": 0 })))
}
