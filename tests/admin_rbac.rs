use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn super_admin_can_create_roles_and_assign_scoped_staff_permissions(app: Application) -> laravel::Result<()> {
    let regular = User::factory().create().await?;
    let super_admin = User::factory().super_admin().create().await?;

    app.get("/api/v1/admin/roles")
        .acting_as(&regular)
        .await
        .assert_forbidden();

    let role_res = app
        .post("/api/v1/admin/roles")
        .acting_as(&super_admin)
        .json(json!({
            "slug": "audit_viewer",
            "name": "Audit Viewer",
            "description": "Can inspect audit logs only",
            "permissions": ["audit.view"]
        }))
        .await;
    role_res.assert_created();
    let role_id = role_res.json()["role"]["id"].as_i64().unwrap();

    let staff_res = app
        .post("/api/v1/admin/staff")
        .acting_as(&super_admin)
        .json(json!({
            "name": "Nadia Ops",
            "username": "nadia_ops",
            "email": "nadia@vaultpay.local",
            "mobile": "+15559998877",
            "password": "StaffPassword123!",
            "role_ids": [role_id]
        }))
        .await;
    staff_res.assert_created();
    let staff_id = staff_res.json()["staff"]["id"].as_i64().unwrap();
    let staff_user = User::find_or_fail(staff_id).await?;

    // Staff user with `audit.view` can read audit logs, but cannot manage roles.
    app.get("/api/v1/admin/audit-logs")
        .acting_as(&staff_user)
        .await
        .assert_ok();

    app.get("/api/v1/admin/roles")
        .acting_as(&staff_user)
        .await
        .assert_forbidden();

    Ok(())
}
