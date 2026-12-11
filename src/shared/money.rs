use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::shared::DomainError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Newtype)]
pub struct Money(pub i64);

impl Money {
    pub const ZERO: Self = Self(0);

    pub const fn from_minor(minor: i64) -> Self {
        Self(minor)
    }

    pub const fn minor(self) -> i64 {
        self.0
    }

    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn checked_add(self, other: Self) -> Result<Self, DomainError> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(DomainError::ArithmeticOverflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self, DomainError> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or(DomainError::ArithmeticOverflow)
    }

    pub fn checked_mul(self, factor: i64) -> Result<Self, DomainError> {
        self.0
            .checked_mul(factor)
            .map(Self)
            .ok_or(DomainError::ArithmeticOverflow)
    }

    /// Calculates `fixed + floor(self * bps / 10_000)` clamped to `[min_minor, max_minor]`.
    pub fn fee_from_bps(
        self,
        fixed_minor: i64,
        bps: i32,
        min_minor: Option<i64>,
        max_minor: Option<i64>,
    ) -> Result<Self, DomainError> {
        if self.0 < 0 || fixed_minor < 0 || bps < 0 {
            return Err(DomainError::ArithmeticOverflow);
        }

        let pct_part = (i128::from(self.0) * i128::from(bps)) / 10_000;
        let mut fee = i128::from(fixed_minor) + pct_part;

        if let Some(min) = min_minor {
            fee = fee.max(i128::from(min));
        }

        if let Some(max) = max_minor {
            fee = fee.min(i128::from(max));
        }

        i64::try_from(fee)
            .map(Self)
            .map_err(|_| DomainError::ArithmeticOverflow)
    }

    /// Splits a gross amount into `(admin_share, user_net)` where `admin_share + user_net == self`.
    pub fn split_bps(self, share_bps: i32) -> Result<(Self, Self), DomainError> {
        if self.0 < 0 || !(0..=10_000).contains(&share_bps) {
            return Err(DomainError::ArithmeticOverflow);
        }

        let admin_share_i128 = (i128::from(self.0) * i128::from(share_bps)) / 10_000;
        let admin_share = i64::try_from(admin_share_i128).map_err(|_| DomainError::ArithmeticOverflow)?;
        let user_net = self.0 - admin_share;

        Ok((Self(admin_share), Self(user_net)))
    }
}

pub fn is_valid_currency_code(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_arithmetic_handles_bounds() {
        let a = Money::from_minor(1_500);
        let b = Money::from_minor(500);

        assert_eq!(a.checked_add(b).unwrap(), Money::from_minor(2_000));
        assert_eq!(a.checked_sub(b).unwrap(), Money::from_minor(1_000));
        assert_eq!(a.checked_mul(3).unwrap(), Money::from_minor(4_500));

        assert!(Money::from_minor(i64::MAX).checked_add(Money::from_minor(1)).is_err());
        assert!(Money::from_minor(i64::MIN).checked_sub(Money::from_minor(1)).is_err());
    }

    #[test]
    fn fee_from_bps_applies_fixed_pct_and_caps() {
        let amt = Money::from_minor(10_000); // $100.00
        let fee = amt.fee_from_bps(50, 100, Some(100), Some(500)).unwrap(); // $0.50 + 1% ($1.00) = $1.50
        assert_eq!(fee, Money::from_minor(150));

        let small = Money::from_minor(100); // $1.00
        let min_fee = small.fee_from_bps(0, 100, Some(75), Some(500)).unwrap();
        assert_eq!(min_fee, Money::from_minor(75));

        let huge = Money::from_minor(10_000_000);
        let max_fee = huge.fee_from_bps(100, 200, Some(50), Some(500)).unwrap();
        assert_eq!(max_fee, Money::from_minor(500));
    }

    #[test]
    fn split_bps_always_conserves_total() {
        for gross in [0_i64, 1, 2, 7, 99, 100, 123_456] {
            for bps in [0_i32, 1, 1500, 3333, 5000, 10_000] {
                let total = Money::from_minor(gross);
                let (admin, user) = total.split_bps(bps).unwrap();
                assert_eq!(admin.minor() + user.minor(), gross);
                assert!(!admin.is_negative());
                assert!(!user.is_negative());
            }
        }
    }

    #[test]
    fn currency_code_validation() {
        assert!(is_valid_currency_code("USD"));
        assert!(is_valid_currency_code("EGP"));
        assert!(!is_valid_currency_code("usd"));
        assert!(!is_valid_currency_code("US"));
        assert!(!is_valid_currency_code("USDD"));
    }
}
