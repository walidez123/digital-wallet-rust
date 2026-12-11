use app::models::User;
use app::modules::identity::mail::{EmailVerificationCodeMail, PasswordResetCodeMail};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_register_and_receive_bearer_token_and_verification_mail(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let response = app
        .post("/api/v1/auth/register")
        .json(json!({
            "name": "Tariq Mansour",
            "username": "Tariq_M",
            "email": "Tariq@Example.com",
            "mobile": "+20 109-221-4410",
            "default_currency": "egp",
            "password": "StrongPassword123!",
            "password_confirmation": "StrongPassword123!",
            "device_name": "ios-app"
        }))
        .await;

    response.assert_created();
    let token = response.json()["token"]
        .as_str()
        .expect("token should be present")
        .to_owned();
    assert!(token.starts_with("vpt_"));
    assert_eq!(response.json()["user"]["username"], "tariq_m");
    assert_eq!(response.json()["user"]["email"], "tariq@example.com");
    assert_eq!(response.json()["user"]["mobile"], "+201092214410");
    assert_eq!(response.json()["user"]["default_currency"], "EGP");
    assert_eq!(response.json()["user"]["email_verified"], false);

    mail.assert_queued::<EmailVerificationCodeMail>();

    app.get("/api/v1/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("user.username", "tariq_m");

    Ok(())
}

#[laravel::test]
async fn users_can_login_with_email_username_or_mobile_and_logout(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        username: "sara_m",
        email: "sara@example.com",
        mobile: "+201001112233",
        password: "SecretPassword123!",
    })
    .await?;

    for identifier in [user.email.as_str(), "@sara_m", "+201001112233"] {
        let res = app
            .post("/api/v1/auth/login")
            .json(json!({
                "identifier": identifier,
                "password": "SecretPassword123!",
                "device_name": "cli"
            }))
            .await;

        res.assert_ok();
        let token = res.json()["token"].as_str().unwrap().to_owned();

        app.post("/api/v1/auth/logout").token(&token).await.assert_ok();

        app.get("/api/v1/me").token(&token).await.assert_unauthorized();
    }

    app.post("/api/v1/auth/login")
        .json(json!({
            "identifier": "sara_m",
            "password": "WrongPassword!"
        }))
        .await
        .assert_unauthorized()
        .assert_json_path("error", "invalid_credentials");

    Ok(())
}

#[laravel::test]
async fn logout_other_devices_and_password_reset_revoke_tokens(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let _user = create!(User::factory() {
        email: "omar@example.com",
        password: "OldPassword123!",
    })
    .await?;

    let login1 = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": "omar@example.com", "password": "OldPassword123!" }))
        .await;
    login1.assert_ok();
    let token1 = login1.json()["token"].as_str().unwrap().to_owned();

    let login2 = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": "omar@example.com", "password": "OldPassword123!" }))
        .await;
    login2.assert_ok();
    let token2 = login2.json()["token"].as_str().unwrap().to_owned();

    app.post("/api/v1/auth/logout-other-devices")
        .token(&token1)
        .await
        .assert_ok();

    app.get("/api/v1/me").token(&token1).await.assert_ok();
    app.get("/api/v1/me").token(&token2).await.assert_unauthorized();

    app.post("/api/v1/auth/forgot-password")
        .json(json!({ "email": "omar@example.com" }))
        .await
        .assert_ok();

    let reset_emails = mail.queued::<PasswordResetCodeMail>();
    let reset_token = reset_emails[0].mailable().token.clone();

    app.post("/api/v1/auth/reset-password")
        .json(json!({
            "email": "omar@example.com",
            "token": reset_token,
            "password": "NewPassword123!",
            "password_confirmation": "NewPassword123!",
        }))
        .await
        .assert_ok();

    app.get("/api/v1/me").token(&token1).await.assert_unauthorized();

    app.post("/api/v1/auth/login")
        .json(json!({ "identifier": "omar@example.com", "password": "NewPassword123!" }))
        .await
        .assert_ok();

    Ok(())
}
