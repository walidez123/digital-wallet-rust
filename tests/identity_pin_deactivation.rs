use app::models::User;
use app::modules::identity::actions;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn pin_locks_after_five_failed_attempts(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "Password123!" }).await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": user.email, "password": "Password123!" }))
        .await;
    let token = login.json()["token"].as_str().unwrap().to_owned();

    app.put("/api/v1/me/pin")
        .token(&token)
        .json(json!({
            "current_password": "Password123!",
            "pin": "4829"
        }))
        .await
        .assert_ok();

    let mut refreshed = User::find_or_fail(user.id).await?;
    assert!(refreshed.has_pin());

    for _ in 0..4 {
        assert!(actions::verify_pin(&mut refreshed, "0000").await.is_err());
        refreshed = User::find_or_fail(user.id).await?;
    }

    let fifth = actions::verify_pin(&mut refreshed, "0000").await;
    assert!(fifth.is_err());

    let locked = User::find_or_fail(user.id).await?;
    assert!(locked.is_pin_locked());

    app.travel(16.minutes());
    let mut unlocked = User::find_or_fail(user.id).await?;
    actions::verify_pin(&mut unlocked, "4829").await?;

    Ok(())
}

#[laravel::test]
async fn users_can_deactivate_their_account_and_tokens_are_revoked(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "Password123!" }).await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": user.email, "password": "Password123!" }))
        .await;
    let token = login.json()["token"].as_str().unwrap().to_owned();

    app.put("/api/v1/me/pin")
        .token(&token)
        .json(json!({
            "current_password": "Password123!",
            "pin": "1234"
        }))
        .await
        .assert_ok();

    app.post("/api/v1/me/deactivate")
        .token(&token)
        .json(json!({
            "password": "Password123!",
            "pin": "1234"
        }))
        .await
        .assert_ok();

    app.get("/api/v1/me").token(&token).await.assert_unauthorized();

    app.post("/api/v1/auth/login")
        .json(json!({ "identifier": user.email, "password": "Password123!" }))
        .await
        .assert_forbidden()
        .assert_json_path("error", "account_deactivated");

    Ok(())
}
