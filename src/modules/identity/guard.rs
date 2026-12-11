use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::db::{self, values};
use laravel::prelude::*;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};

use crate::modules::identity::models::{PersonalAccessToken, User};

pub fn hash_token(plain: &str) -> String {
    hex::encode(Sha256::digest(plain.as_bytes()))
}

#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let hash = hash_token(token);
        let now = laravel::now().timestamp();

        let Some(record) = PersonalAccessToken::query()
            .filter(
                PersonalAccessToken::token_hash.eq(&hash)
                    & PersonalAccessToken::revoked_at.is_null()
                    & (PersonalAccessToken::expires_at.is_null() | PersonalAccessToken::expires_at.gt(now)),
            )
            .first()
            .await?
        else {
            return Ok(None);
        };

        let Some(user) = User::find(record.user_id).await? else {
            return Ok(None);
        };

        if user.is_deactivated() {
            return Ok(None);
        }

        let should_touch = record
            .last_used_at
            .is_none_or(|last| last < laravel::now().minus(1.minute()).timestamp());

        if should_touch {
            db::table("personal_access_tokens")
                .filter(db::col("id").eq(record.id))
                .update(values! { last_used_at: now, updated_at: now })
                .await?;
        }

        Ok(Some(user))
    }
}
