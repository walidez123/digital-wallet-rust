use laravel::errors::Status;

#[derive(Debug, thiserror::Error, Status)]
pub enum DomainError {
    #[error("Insufficient funds to complete this operation.")]
    #[status(422)]
    InsufficientFunds,

    #[error("Account is frozen: {reason}")]
    #[status(423)]
    AccountFrozen { reason: String },

    #[error("This account has been deactivated.")]
    #[status(403)]
    AccountDeactivated,

    #[error("Email verification is required before using this feature.")]
    #[status(403)]
    EmailNotVerified,

    #[error("These credentials do not match our records.")]
    #[status(401)]
    InvalidCredentials,

    #[error("Invalid transaction PIN. {remaining_attempts} attempt(s) remaining.")]
    #[status(422)]
    InvalidPin { remaining_attempts: i32 },

    #[error("Please set a transaction PIN before performing this operation.")]
    #[status(422)]
    PinNotSet,

    #[error("Too many failed PIN attempts. Try again later.")]
    #[status(429)]
    PinLocked,

    #[error("Transaction exceeds your {scope} outgoing limit.")]
    #[status(422)]
    LimitExceeded { scope: String },

    #[error("Exchange rate changed beyond the allowed tolerance. Please refresh your quote.")]
    #[status(409)]
    RateDriftExceeded,

    #[error("Account cannot be deactivated: {reason}")]
    #[status(422)]
    DeactivationBlocked { reason: String },

    #[error("Unsupported currency code: {code}")]
    #[status(422)]
    CurrencyUnsupported { code: String },

    #[error("{message}")]
    #[status(409)]
    InvalidStateTransition { message: String },

    #[error("Duplicate idempotency key for an incompatible operation.")]
    #[status(409)]
    DuplicateRequest,

    #[error("Outgoing transfers and withdrawals are temporarily paused by administration.")]
    #[status(503)]
    SystemPaused,

    #[error("You cannot perform this action on your own account.")]
    #[status(403)]
    SelfActionForbidden,

    #[error("Financial arithmetic overflow detected.")]
    #[status(500)]
    ArithmeticOverflow,

    #[error("Ledger entries do not balance.")]
    #[status(500)]
    UnbalancedLedger,
}

impl DomainError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InsufficientFunds => "insufficient_funds",
            Self::AccountFrozen { .. } => "account_frozen",
            Self::AccountDeactivated => "account_deactivated",
            Self::EmailNotVerified => "email_not_verified",
            Self::InvalidCredentials => "invalid_credentials",
            Self::InvalidPin { .. } => "invalid_pin",
            Self::PinNotSet => "pin_not_set",
            Self::PinLocked => "pin_locked",
            Self::LimitExceeded { .. } => "limit_exceeded",
            Self::RateDriftExceeded => "rate_drift_exceeded",
            Self::DeactivationBlocked { .. } => "deactivation_blocked",
            Self::CurrencyUnsupported { .. } => "currency_unsupported",
            Self::InvalidStateTransition { .. } => "invalid_state_transition",
            Self::DuplicateRequest => "duplicate_request",
            Self::SystemPaused => "system_paused",
            Self::SelfActionForbidden => "self_action_forbidden",
            Self::ArithmeticOverflow => "arithmetic_overflow",
            Self::UnbalancedLedger => "unbalanced_ledger",
        }
    }
}
