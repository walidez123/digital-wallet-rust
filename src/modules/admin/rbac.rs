use laravel::auth::{Access, policy};
use laravel::cache;
use laravel::db;
use laravel::prelude::*;

use crate::modules::admin::permissions::ALL_PERMISSIONS;
use crate::modules::identity::models::User;

fn cache_key(user_id: i64) -> String {
    format!("rbac:user:{user_id}:perms")
}

pub async fn user_permission_keys(user: &User) -> laravel::Result<Vec<String>> {
    if user.is_super_admin {
        return Ok(ALL_PERMISSIONS.iter().map(|(k, _, _)| (*k).to_owned()).collect());
    }

    let user_id = user.id;
    let key = cache_key(user_id);

    cache::remember(&key, 5.minutes(), async move || {
        db::query!(
            "SELECT DISTINCT p.key
             FROM permissions p
             INNER JOIN role_permissions rp ON rp.permission_id = p.id
             INNER JOIN user_roles ur ON ur.role_id = rp.role_id
             WHERE ur.user_id = {user_id}
             ORDER BY p.key"
        )
        .select_as::<String>()
        .await
    })
    .await
}

pub async fn has_permission(user: &User, key: &str) -> laravel::Result<bool> {
    if user.is_super_admin {
        return Ok(true);
    }

    let keys = user_permission_keys(user).await?;
    Ok(keys.iter().any(|k| k == key))
}

pub async fn forget_user_permissions(user_id: i64) -> laravel::Result<()> {
    cache::forget(&cache_key(user_id)).await?;
    Ok(())
}

pub async fn forget_role_users_permissions(role_id: i64) -> laravel::Result<()> {
    let user_ids: Vec<i64> = db::query!("SELECT user_id FROM user_roles WHERE role_id = {role_id}")
        .select_as()
        .await?;

    for uid in user_ids {
        forget_user_permissions(uid).await?;
    }

    Ok(())
}

pub struct AdminPolicy;

#[policy]
impl AdminPolicy {
    fn before(user: &User) -> Option<bool> {
        user.is_super_admin.then_some(true)
    }

    pub async fn manage_roles(user: &User) -> laravel::Result<Access> {
        Self::check(user, "roles.manage").await
    }

    pub async fn manage_staff(user: &User) -> laravel::Result<Access> {
        Self::check(user, "staff.manage").await
    }

    pub async fn view_audit_logs(user: &User) -> laravel::Result<Access> {
        Self::check(user, "audit.view").await
    }

    pub async fn view_users(user: &User) -> laravel::Result<Access> {
        Self::check(user, "users.view").await
    }

    pub async fn freeze_users(user: &User) -> laravel::Result<Access> {
        Self::check(user, "users.freeze").await
    }

    pub async fn review_deposits(user: &User) -> laravel::Result<Access> {
        Self::check(user, "deposits.review").await
    }

    pub async fn review_withdrawals(user: &User) -> laravel::Result<Access> {
        Self::check(user, "withdrawals.review").await
    }

    pub async fn manage_settings(user: &User) -> laravel::Result<Access> {
        Self::check(user, "settings.manage").await
    }

    pub async fn manage_fx(user: &User) -> laravel::Result<Access> {
        Self::check(user, "fx.manage").await
    }

    pub async fn manage_savings(user: &User) -> laravel::Result<Access> {
        Self::check(user, "savings.manage").await
    }

    pub async fn view_treasury(user: &User) -> laravel::Result<Access> {
        Self::check(user, "treasury.view").await
    }

    pub async fn manage_support(user: &User) -> laravel::Result<Access> {
        Self::check(user, "support.manage").await
    }
}

impl AdminPolicy {
    async fn check(user: &User, perm: &str) -> laravel::Result<Access> {
        if has_permission(user, perm).await? {
            Ok(Access::allow())
        } else {
            Ok(Access::deny(format!("Missing required permission `{perm}`.")))
        }
    }
}
