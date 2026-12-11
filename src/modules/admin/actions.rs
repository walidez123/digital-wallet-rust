use laravel::db::{self, values};
use laravel::hash::Password;
use laravel::model::{create, update};
use serde_json::json;

use crate::modules::admin::models::Role;
use crate::modules::admin::permissions::{ALL_PERMISSIONS, seed_permissions_and_default_roles};
use crate::modules::admin::rbac;
use crate::modules::identity::actions::{RequestContext, normalize_mobile, normalize_username};
use crate::modules::identity::models::User;
use crate::shared::DomainError;
use crate::shared::audit::{self, AuditRecord};

pub async fn bootstrap_super_admin(
    name: String,
    username: String,
    email: String,
    mobile: String,
    password: String,
) -> laravel::Result<User> {
    seed_permissions_and_default_roles().await?;

    let username = normalize_username(&username);
    let email = email.trim().to_lowercase();
    let mobile = normalize_mobile(&mobile)?;
    let now = laravel::now().timestamp();

    let user = if let Some(mut existing) = User::first_where(User::email.eq(&email)).await? {
        update!(existing {
            name: &name,
            username: &username,
            mobile: &mobile,
            is_super_admin: true,
            email_verified_at: Some(existing.email_verified_at.unwrap_or(now)),
        })
        .await?;
        existing
    } else {
        create!(User {
            name: &name,
            username: &username,
            email: &email,
            mobile: &mobile,
            default_currency: "USD",
            email_verified_at: Some(now),
            password: &password,
            is_super_admin: true,
            locale: "en",
            theme: "system",
        })
        .await?
    };

    if let Some(role) = Role::first_where(Role::slug.eq("super_admin")).await? {
        db::table("user_roles")
            .upsert(
                values! { user_id: user.id, role_id: role.id },
                ["user_id", "role_id"],
                ["user_id"],
            )
            .await?;
    }

    rbac::forget_user_permissions(user.id).await?;

    audit::record(AuditRecord {
        actor_user_id: Some(user.id),
        action: "admin.super_admin_bootstrapped".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user.id.to_string()),
        before_json: None,
        after_json: Some(json!({ "email": user.email, "username": user.username })),
        ip_address: None,
        user_agent: Some("cli".to_owned()),
    })
    .await?;

    Ok(user)
}

pub async fn create_role(
    actor: &User,
    slug: String,
    name: String,
    description: Option<String>,
    permission_keys: Vec<String>,
    ctx: RequestContext,
) -> laravel::Result<Role> {
    seed_permissions_and_default_roles().await?;
    validate_permission_keys(&permission_keys)?;

    let role = db::transaction(async |_| {
        let role = create!(Role {
            slug: slug.trim().to_lowercase(),
            name: name.trim(),
            description,
            is_system: false,
        })
        .await?;

        sync_role_permissions(role.id, &permission_keys).await?;
        Ok(role)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.role_created".to_owned(),
        target_type: Some("role".to_owned()),
        target_id: Some(role.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "slug": role.slug,
            "permissions": permission_keys,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(role)
}

pub async fn update_role(
    actor: &User,
    mut role: Role,
    name: Option<String>,
    description: Option<String>,
    permission_keys: Option<Vec<String>>,
    ctx: RequestContext,
) -> laravel::Result<Role> {
    if role.slug == "super_admin" {
        return Err(DomainError::InvalidStateTransition {
            message: "The super_admin role cannot be modified.".to_owned(),
        }
        .into());
    }

    if let Some(ref keys) = permission_keys {
        seed_permissions_and_default_roles().await?;
        validate_permission_keys(keys)?;
    }

    let next_name = name.unwrap_or_else(|| role.name.clone());
    let next_desc = description.or_else(|| role.description.clone());
    let role_id = role.id;

    db::transaction(async |_| {
        update!(role {
            name: next_name,
            description: next_desc,
        })
        .await?;

        if let Some(ref keys) = permission_keys {
            sync_role_permissions(role_id, keys).await?;
        }

        Ok(())
    })
    .await?;

    rbac::forget_role_users_permissions(role_id).await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.role_updated".to_owned(),
        target_type: Some("role".to_owned()),
        target_id: Some(role_id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "name": role.name,
            "permissions": permission_keys,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(role)
}

pub async fn delete_role(actor: &User, role: Role, ctx: RequestContext) -> laravel::Result<()> {
    if role.is_system {
        return Err(DomainError::InvalidStateTransition {
            message: "System roles cannot be deleted.".to_owned(),
        }
        .into());
    }

    let role_id = role.id;
    let role_slug = role.slug.clone();

    rbac::forget_role_users_permissions(role_id).await?;
    role.delete().await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.role_deleted".to_owned(),
        target_type: Some("role".to_owned()),
        target_id: Some(role_id.to_string()),
        before_json: Some(json!({ "slug": role_slug })),
        after_json: None,
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn create_staff_user(
    actor: &User,
    name: String,
    username: String,
    email: String,
    mobile: String,
    password: Password,
    role_ids: Vec<i64>,
    ctx: RequestContext,
) -> laravel::Result<User> {
    let username = normalize_username(&username);
    let email = email.trim().to_lowercase();
    let mobile = normalize_mobile(&mobile)?;
    let now = laravel::now().timestamp();

    let user = db::transaction(async |_| {
        let user = create!(User {
            name: &name,
            username: &username,
            email: &email,
            mobile: &mobile,
            default_currency: "USD",
            email_verified_at: Some(now),
            password: &password,
            locale: "en",
            theme: "system",
        })
        .await?;

        assign_roles_inner(actor, user.id, &role_ids).await?;
        Ok(user)
    })
    .await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.staff_created".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(user.id.to_string()),
        before_json: None,
        after_json: Some(json!({
            "username": user.username,
            "role_ids": role_ids,
        })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(user)
}

pub async fn assign_user_roles(
    actor: &User,
    target_user: &User,
    role_ids: Vec<i64>,
    ctx: RequestContext,
) -> laravel::Result<()> {
    if target_user.is_super_admin && !actor.is_super_admin {
        return Err(DomainError::SelfActionForbidden.into());
    }

    db::transaction(async |_| assign_roles_inner(actor, target_user.id, &role_ids).await).await?;
    rbac::forget_user_permissions(target_user.id).await?;

    audit::record(AuditRecord {
        actor_user_id: Some(actor.id),
        action: "admin.staff_roles_updated".to_owned(),
        target_type: Some("user".to_owned()),
        target_id: Some(target_user.id.to_string()),
        before_json: None,
        after_json: Some(json!({ "role_ids": role_ids })),
        ip_address: ctx.ip_address,
        user_agent: ctx.user_agent,
    })
    .await?;

    Ok(())
}

async fn assign_roles_inner(actor: &User, user_id: i64, role_ids: &[i64]) -> laravel::Result<()> {
    if !role_ids.is_empty() {
        let super_role = Role::first_where(Role::slug.eq("super_admin")).await?;
        if let Some(sr) = super_role
            && role_ids.contains(&sr.id)
            && !actor.is_super_admin
        {
            return Err(DomainError::SelfActionForbidden.into());
        }

        let found_count = db::query!("SELECT COUNT(*) FROM roles WHERE id IN ({...role_ids})")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);

        if usize::try_from(found_count).unwrap_or(0) != role_ids.len() {
            return Err(DomainError::InvalidStateTransition {
                message: "One or more specified roles do not exist.".to_owned(),
            }
            .into());
        }
    }

    db::table("user_roles")
        .filter(db::col("user_id").eq(user_id))
        .delete()
        .await?;

    if !role_ids.is_empty() {
        let rows: Vec<_> = role_ids
            .iter()
            .map(|role_id| values! { user_id: user_id, role_id: *role_id })
            .collect();
        db::table("user_roles").insert(rows).await?;
    }

    Ok(())
}

async fn sync_role_permissions(role_id: i64, permission_keys: &[String]) -> laravel::Result<()> {
    db::table("role_permissions")
        .filter(db::col("role_id").eq(role_id))
        .delete()
        .await?;

    if permission_keys.is_empty() {
        return Ok(());
    }

    let perm_ids: Vec<i64> = db::query!("SELECT id FROM permissions WHERE key IN ({...permission_keys})")
        .select_as()
        .await?;

    let rows: Vec<_> = perm_ids
        .into_iter()
        .map(|permission_id| values! { role_id: role_id, permission_id: permission_id })
        .collect();

    if !rows.is_empty() {
        db::table("role_permissions").insert(rows).await?;
    }

    Ok(())
}

fn validate_permission_keys(keys: &[String]) -> Result<(), DomainError> {
    for k in keys {
        if !ALL_PERMISSIONS.iter().any(|(known, _, _)| known == k) {
            return Err(DomainError::InvalidStateTransition {
                message: format!("Unknown permission key: `{k}`."),
            });
        }
    }
    Ok(())
}
