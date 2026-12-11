use laravel::config::Section;

#[derive(Clone, Section)]
pub struct WalletConfig {
    /// Base reference currency for cross-currency normalization and default settings.
    #[env("WALLET_BASE_CURRENCY", default = "USD")]
    pub base_currency: String,

    /// Personal access token lifetime in days.
    #[env("WALLET_TOKEN_TTL_DAYS", default = 30)]
    pub token_ttl_days: i64,

    /// Email verification code lifetime in minutes.
    #[env("WALLET_VERIFICATION_TTL_MINUTES", default = 60)]
    pub verification_code_ttl_minutes: i64,

    /// Password reset token lifetime in minutes.
    #[env("WALLET_PASSWORD_RESET_TTL_MINUTES", default = 60)]
    pub password_reset_ttl_minutes: i64,

    /// Maximum allowed basis-point FX rate drift between client quote and execution.
    #[env("WALLET_FX_DRIFT_TOLERANCE_BPS", default = 50)]
    pub fx_drift_tolerance_bps: i32,
}
