use laravel::db::{self, values};

pub const ALL_PERMISSIONS: &[(&str, &str, &str)] = &[
    ("users.view", "users", "View user profiles and account details"),
    ("users.freeze", "users", "Freeze or unfreeze user accounts"),
    ("deposits.review", "wallet", "Approve or reject bank deposit receipts"),
    ("withdrawals.review", "wallet", "Approve or reject withdrawal requests"),
    (
        "settings.manage",
        "settings",
        "Update wallet fees, limits, and deposit instructions",
    ),
    ("fx.manage", "fx", "Manage supported currencies and exchange rates"),
    ("savings.manage", "savings", "Create and manage savings plans"),
    (
        "treasury.view",
        "treasury",
        "View platform revenue and ledger reconciliation",
    ),
    (
        "support.manage",
        "support",
        "Respond to and manage customer support tickets",
    ),
    ("audit.view", "audit", "Inspect immutable audit logs"),
    ("roles.manage", "rbac", "Create, edit, and delete RBAC roles"),
    ("staff.manage", "rbac", "Create staff users and assign roles"),
];

pub const DEFAULT_ROLES: &[(&str, &str, &str, &[&str])] = &[
    (
        "super_admin",
        "Super Admin",
        "Full system control across all modules",
        &[],
    ),
    (
        "finance_ops",
        "Finance Operations",
        "Review deposits, withdrawals, FX rates, and treasury",
        &[
            "users.view",
            "deposits.review",
            "withdrawals.review",
            "fx.manage",
            "treasury.view",
        ],
    ),
    (
        "support_agent",
        "Support Agent",
        "Handle customer support tickets and view user accounts",
        &["users.view", "support.manage"],
    ),
    (
        "auditor",
        "Compliance Auditor",
        "Read-only access to audit logs, users, and treasury",
        &["users.view", "treasury.view", "audit.view"],
    ),
];

pub async fn seed_permissions_and_default_roles() -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    let perm_rows: Vec<_> = ALL_PERMISSIONS
        .iter()
        .map(|(key, group, desc)| {
            values! {
                key: *key,
                group_name: *group,
                description: *desc,
                created_at: now,
                updated_at: now,
            }
        })
        .collect();

    db::table("permissions")
        .upsert(perm_rows, ["key"], ["group_name", "description", "updated_at"])
        .await?;

    for (slug, name, desc, perm_keys) in DEFAULT_ROLES {
        db::table("roles")
            .upsert(
                values! {
                    slug: *slug,
                    name: *name,
                    description: *desc,
                    is_system: true,
                    created_at: now,
                    updated_at: now,
                },
                ["slug"],
                ["name", "description", "is_system", "updated_at"],
            )
            .await?;

        let Some(role_id) = db::table("roles")
            .filter(db::col("slug").eq(*slug))
            .value::<i64>("id")
            .await?
        else {
            continue;
        };

        let keys_to_link: Vec<&str> = if *slug == "super_admin" {
            ALL_PERMISSIONS.iter().map(|(k, _, _)| *k).collect()
        } else {
            perm_keys.to_vec()
        };

        if keys_to_link.is_empty() {
            continue;
        }

        let perm_ids: Vec<i64> = db::query!("SELECT id FROM permissions WHERE key IN ({...keys_to_link})")
            .select_as()
            .await?;

        let joins: Vec<_> = perm_ids
            .into_iter()
            .map(|permission_id| values! { role_id: role_id, permission_id: permission_id })
            .collect();

        if !joins.is_empty() {
            db::table("role_permissions")
                .upsert(joins, ["role_id", "permission_id"], ["role_id"])
                .await?;
        }
    }

    Ok(())
}
