use laravel::auth::RequestGuard;
use laravel::broadcast::Channels;
use laravel::prelude::*;

use crate::modules::identity::guard::ApiTokens;
use crate::modules::identity::models::User;
use crate::modules::social::chat;

pub fn routes(channel: &mut Channels) {
    channel.private("user.{user_id}", authorize_user_channel);
    channel.private("conversation.{conversation_id}", authorize_conversation_channel);
}

async fn resolve_channel_user(request: &Request) -> laravel::Result<Option<User>> {
    if let Some(user) = request.user::<User>().await? {
        return Ok(Some(user));
    }
    ApiTokens.user(request).await
}

async fn authorize_user_channel(Params(user_id): Params<i64>, request: Request) -> laravel::Result<bool> {
    let Some(user) = resolve_channel_user(&request).await? else {
        return Ok(false);
    };
    Ok(!user.is_deactivated() && user.id == user_id)
}

async fn authorize_conversation_channel(
    Params(conversation_id): Params<i64>,
    request: Request,
) -> laravel::Result<bool> {
    let Some(user) = resolve_channel_user(&request).await? else {
        return Ok(false);
    };
    if user.is_deactivated() {
        return Ok(false);
    }
    Ok(chat::require_participant(conversation_id, user.id).await.is_ok())
}
