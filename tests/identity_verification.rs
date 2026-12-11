use app::models::User;
use app::modules::identity::mail::EmailVerificationCodeMail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn unverified_users_must_verify_email_before_protected_actions(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let reg = app
        .post("/api/v1/auth/register")
        .json(json!({
            "name": "Lina Adel",
            "username": "lina_a",
            "email": "lina@example.com",
            "mobile": "+15551234567",
            "default_currency": "USD",
            "password": "StrongPassword123!",
            "password_confirmation": "StrongPassword123!"
        }))
        .await;

    reg.assert_created();
    let token = reg.json()["token"].as_str().unwrap().to_owned();

    app.patch("/api/v1/me")
        .token(&token)
        .json(json!({ "locale": "ar" }))
        .await
        .assert_forbidden()
        .assert_json_path("error", "email_not_verified");

    let sent = mail.queued::<EmailVerificationCodeMail>();
    let code = sent[0].mailable().code.clone();

    app.post("/api/v1/auth/email/verify")
        .token(&token)
        .json(json!({ "code": code }))
        .await
        .assert_ok()
        .assert_json_path("user.email_verified", true);

    app.patch("/api/v1/me")
        .token(&token)
        .json(json!({ "locale": "ar", "theme": "dark" }))
        .await
        .assert_ok()
        .assert_json_path("user.locale", "ar")
        .assert_json_path("user.theme", "dark");

    Ok(())
}

#[laravel::test]
async fn resend_verification_queues_a_fresh_code(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().unverified() { password: "Password123!" }).await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": user.email, "password": "Password123!" }))
        .await;
    login.assert_ok();
    let token = login.json()["token"].as_str().unwrap().to_owned();

    app.post("/api/v1/auth/email/resend").token(&token).await.assert_ok();

    let sent = mail.queued::<EmailVerificationCodeMail>();
    assert_eq!(sent.len(), 1);
    let code = sent[0].mailable().code.clone();

    app.post("/api/v1/auth/email/verify")
        .token(&token)
        .json(json!({ "code": code }))
        .await
        .assert_ok();

    Ok(())
}
