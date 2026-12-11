use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserStatus {
    Active,
    Frozen,
    Deactivated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VerificationPurpose {
    EmailVerification,
    PasswordReset,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub username: String,
    pub email: String,
    pub mobile: String,
    #[default]
    pub default_currency: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub transaction_pin_hash: Option<PasswordHash>,
    #[default]
    #[serde(skip)]
    pub pin_failed_attempts: i32,
    #[serde(skip)]
    pub pin_locked_until: Option<Timestamp>,
    #[default]
    pub is_super_admin: bool,
    #[default]
    pub status: UserStatus,
    pub frozen_at: Option<Timestamp>,
    pub frozen_reason: Option<String>,
    pub frozen_by_user_id: Option<i64>,
    pub deactivated_at: Option<Timestamp>,
    pub custom_daily_limit_minor: Option<i64>,
    pub custom_monthly_limit_minor: Option<i64>,
    #[default]
    pub locale: String,
    #[default]
    pub theme: String,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    pub fn is_active(&self) -> bool {
        self.status == UserStatus::Active
    }

    pub fn is_frozen(&self) -> bool {
        self.status == UserStatus::Frozen
    }

    pub fn is_deactivated(&self) -> bool {
        self.status == UserStatus::Deactivated
    }

    pub fn has_pin(&self) -> bool {
        self.transaction_pin_hash.is_some()
    }

    pub fn is_pin_locked(&self) -> bool {
        self.pin_locked_until
            .is_some_and(|until| until > laravel::now().timestamp())
    }

    pub fn has_verified_email(&self) -> bool {
        self.email_verified_at.is_some()
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        let mobile_suffix = fake.unique().number(1_000_000..=9_999_999);
        create!(User {
            name: fake.name(),
            username: fake.unique().user_name().to_lowercase(),
            email: fake.unique().email(),
            mobile: format!("+1555{mobile_suffix}"),
            default_currency: "USD",
            email_verified_at: laravel::now().timestamp(),
            password: "password",
            locale: "en",
            theme: "system",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn super_admin(self) -> Self {
        self.state(|user, _| user.is_super_admin(true))
    }

    pub fn frozen(self, reason: impl Into<String>) -> Self {
        let reason = reason.into();
        self.state(move |user, _| {
            user.status(UserStatus::Frozen)
                .frozen_at(Some(laravel::now().timestamp()))
                .frozen_reason(Some(reason.clone()))
        })
    }

    pub fn deactivated(self) -> Self {
        self.state(|user, _| {
            user.status(UserStatus::Deactivated)
                .deactivated_at(Some(laravel::now().timestamp()))
        })
    }

    pub fn with_pin(self, pin: &str) -> Self {
        let pin = pin.to_owned();
        self.state(move |user, _| user.transaction_pin_hash(pin.clone()))
    }
}

#[model]
pub struct PersonalAccessToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct VerificationCode {
    pub id: i64,
    pub user_id: i64,
    pub purpose: VerificationPurpose,
    #[serde(skip)]
    pub code_hash: String,
    pub expires_at: Timestamp,
    pub consumed_at: Option<Timestamp>,
    pub created_at: Timestamp,
}
