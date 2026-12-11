use laravel::console::{Console, command};

use crate::modules::admin::actions;

/// Bootstrap or promote the Super Admin account and seed default RBAC roles and permissions.
#[command("admin:seed-super-admin")]
pub async fn seed_super_admin(
    /// Display name for the Super Admin.
    #[arg(long, default_value = "Super Admin")]
    name: String,
    /// Unique lowercase username.
    #[arg(long, default_value = "superadmin")]
    username: String,
    /// Login email address.
    #[arg(long, default_value = "admin@vaultpay.local")]
    email: String,
    /// E.164 mobile number.
    #[arg(long, default_value = "+15550000001")]
    mobile: String,
    /// Account password.
    #[arg(long, default_value = "ChangeMeImmediately123!")]
    password: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let user = actions::bootstrap_super_admin(name, username, email, mobile, password).await?;

    console.success(format!(
        "Super Admin ready: id={} username=@{} email={}",
        user.id, user.username, user.email
    ));

    Ok(())
}
