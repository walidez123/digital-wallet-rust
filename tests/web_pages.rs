use laravel::testing::prelude::*;

#[laravel::test]
async fn all_inertia_web_pages_render_ok(app: Application) {
    let paths = [
        "/",
        "/login",
        "/register",
        "/verify",
        "/reset-password",
        "/savings",
        "/social",
        "/support",
        "/notifications",
        "/profile",
        "/admin",
    ];

    for path in paths {
        app.get(path).await.assert_ok();
    }
}
