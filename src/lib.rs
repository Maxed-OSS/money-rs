//! Exact decimal money arithmetic with currency-aware rounding and lossless allocation.
//!
//! `money-rs` represents amounts as a signed integer count of minor units (cents,
//! pennies, fils) plus a [`Currency`] that fixes the number of decimal places. Because
//! the value is stored as an integer, addition, subtraction and scaling never drift the
//! way binary floating point does. When a fractional minor unit is unavoidable, rounding
//! is explicit and defaults to banker's rounding (round half to even). Splitting a sum
//! across recipients is done with the largest-remainder method so the parts always add
//! back up to the original to the last cent.
//!
//! ```
//! use money_rs::{Money, Currency, Rounding};
//!
//! let price = Money::from_major_minor(19, 99, Currency::USD).unwrap();
//! let tax = price.mul_round(0.0825, Rounding::HalfEven);
//! assert_eq!(tax.to_string(), "$1.65");
//!
//! // Split a dollar three ways with no lost cents.
//! let parts = Money::from_minor(100, Currency::USD).allocate_evenly(3);
//! let total: i64 = parts.iter().map(|m| m.minor_units()).sum();
//! assert_eq!(total, 100);
//! ```

use std::cmp::Ordering;
use std::fmt;

/// A currency, defined by its ISO-like code, display symbol and number of decimal places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Currency {
    code: &'static str,
    symbol: &'static str,
    exponent: u32,
}

impl Currency {
    /// United States dollar (2 decimal places).
    pub const USD: Currency = Currency { code: "USD", symbol: "$", exponent: 2 };
    /// Euro (2 decimal places).
    pub const EUR: Currency = Currency { code: "EUR", symbol: "\u{20ac}", exponent: 2 };
    /// Pound sterling (2 decimal places).
    pub const GBP: Currency = Currency { code: "GBP", symbol: "\u{a3}", exponent: 2 };
    /// Japanese yen (0 decimal places).
    pub const JPY: Currency = Currency { code: "JPY", symbol: "\u{a5}", exponent: 0 };
    /// Bahraini dinar (3 decimal places).
    pub const BHD: Currency = Currency { code: "BHD", symbol: "BD", exponent: 3 };

    /// Build a custom currency from a code, symbol and decimal-place count.
    pub const fn new(code: &'static str, symbol: &'static str, exponent: u32) -> Currency {
        Currency { code, symbol, exponent }
    }

    /// The ISO-like currency code, for example `"USD"`.
    pub const fn code(&self) -> &'static str {
        self.code
    }

    /// The display symbol, for example `"$"`.
    pub const fn symbol(&self) -> &'static str {
        self.symbol
    }

    /// The number of decimal places this currency uses.
    pub const fn exponent(&self) -> u32 {
        self.exponent
    }

    /// The number of minor units in one major unit, for example `100` for USD.
    pub const fn subunit(&self) -> i64 {
        let mut factor: i64 = 1;
        let mut e = self.exponent;
        while e > 0 {
            factor *= 10;
            e -= 1;
        }
        factor
    }
}

/// Rounding strategy used when an operation produces a fractional minor unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// Round half to even (banker's rounding). The default and the bias-free choice.
    HalfEven,
    /// Round half away from zero (the schoolbook rule).
    HalfUp,
    /// Always round toward negative infinity.
    Floor,
    /// Always round toward positive infinity.
    Ceil,
    /// Always round toward zero.
    Truncate,
}

impl Default for Rounding {
    fn default() -> Self {
        Rounding::HalfEven
    }
}

/// Errors that can arise when constructing or combining money values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyError {
    /// Two amounts in different currencies were combined.
    CurrencyMismatch,
    /// A minor-unit component was out of range for the currency.
    InvalidMinor,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoneyError::CurrencyMismatch => write!(f, "currency mismatch"),
            MoneyError::InvalidMinor => write!(f, "minor component out of range for currency"),
        }
    }
}

impl std::error::Error for MoneyError {}

/// An exact monetary amount: a signed count of minor units plus its [`Currency`].
#[derive(Clone, Copy, Debug)]
pub struct Money {
    minor_units: i64,
    currency: Currency,
}

impl Money {
    /// Create a value directly from a count of minor units (cents).
    pub const fn from_minor(minor_units: i64, currency: Currency) -> Money {
        Money { minor_units, currency }
    }

    /// Create a value from whole and fractional parts, for example `(19, 99)` for $19.99.
    ///
    /// `minor` must be non-negative and smaller than the currency's subunit count. The
    /// sign of the result follows `major`; for amounts between -1 and 0 use
    /// [`Money::from_minor`].
    pub fn from_major_minor(major: i64, minor: i64, currency: Currency) -> Result<Money, MoneyError> {
        let subunit = currency.subunit();
        if minor < 0 || minor >= subunit {
            return Err(MoneyError::InvalidMinor);
        }
        let magnitude = major.unsigned_abs() as i64 * subunit + minor;
        let signed = if major < 0 { -magnitude } else { magnitude };
        Ok(Money { minor_units: signed, currency })
    }

    /// A zero amount in the given currency.
    pub const fn zero(currency: Currency) -> Money {
        Money { minor_units: 0, currency }
    }

    /// The underlying count of minor units.
    pub const fn minor_units(&self) -> i64 {
        self.minor_units
    }

    /// The currency of this amount.
    pub const fn currency(&self) -> Currency {
        self.currency
    }

    /// True when the amount is exactly zero.
    pub const fn is_zero(&self) -> bool {
        self.minor_units == 0
    }

    /// True when the amount is below zero.
    pub const fn is_negative(&self) -> bool {
        self.minor_units < 0
    }

    /// The absolute value of the amount.
    pub const fn abs(&self) -> Money {
        Money { minor_units: self.minor_units.abs(), currency: self.currency }
    }

    /// The negation of the amount.
    pub const fn negate(&self) -> Money {
        Money { minor_units: -self.minor_units, currency: self.currency }
    }

    /// Add two amounts, returning [`MoneyError::CurrencyMismatch`] if currencies differ.
    pub fn add(&self, other: &Money) -> Result<Money, MoneyError> {
        self.ensure_same(other)?;
        Ok(Money { minor_units: self.minor_units + other.minor_units, currency: self.currency })
    }

    /// Subtract another amount, returning [`MoneyError::CurrencyMismatch`] if currencies differ.
    pub fn sub(&self, other: &Money) -> Result<Money, MoneyError> {
        self.ensure_same(other)?;
        Ok(Money { minor_units: self.minor_units - other.minor_units, currency: self.currency })
    }

    /// Multiply by an exact integer factor. No rounding is needed.
    pub fn mul_int(&self, factor: i64) -> Money {
        Money { minor_units: self.minor_units * factor, currency: self.currency }
    }

    /// Multiply by a real factor (a rate, percentage or fraction), rounding the result
    /// to whole minor units with the given [`Rounding`] strategy.
    pub fn mul_round(&self, factor: f64, mode: Rounding) -> Money {
        let exact = self.minor_units as f64 * factor;
        Money { minor_units: round_to_int(exact, mode), currency: self.currency }
    }

    /// Convert the amount to the major-unit value as `f64`, for display or reporting only.
    pub fn to_f64(&self) -> f64 {
        self.minor_units as f64 / self.currency.subunit() as f64
    }

    /// Split the amount into `n` parts as evenly as possible. The parts always sum back to
    /// the original amount; leftover minor units are handed out one at a time to the first
    /// parts (largest-remainder method).
    pub fn allocate_evenly(&self, n: usize) -> Vec<Money> {
        assert!(n > 0, "cannot allocate into zero parts");
        let ratios = vec![1i64; n];
        self.allocate(&ratios)
    }

    /// Split the amount across the given integer ratios with no lost minor units.
    ///
    /// Each recipient gets the floor of its proportional share; the remainder is then
    /// distributed one minor unit at a time to the recipients with the largest fractional
    /// part, so the parts always sum exactly to the original amount. Panics if `ratios` is
    /// empty or sums to zero.
    pub fn allocate(&self, ratios: &[i64]) -> Vec<Money> {
        assert!(!ratios.is_empty(), "cannot allocate across an empty ratio list");
        let total_ratio: i64 = ratios.iter().sum();
        assert!(total_ratio != 0, "allocation ratios must not sum to zero");

        let sign = if self.minor_units < 0 { -1i64 } else { 1i64 };
        let amount = self.minor_units.abs();

        // floor share + remainder for each part
        let mut shares: Vec<i64> = Vec::with_capacity(ratios.len());
        let mut remainders: Vec<(usize, i64)> = Vec::with_capacity(ratios.len());
        let mut allocated: i64 = 0;
        for (i, &r) in ratios.iter().enumerate() {
            let numerator = amount * r;
            let share = numerator / total_ratio;
            let rem = numerator % total_ratio;
            shares.push(share);
            remainders.push((i, rem));
            allocated += share;
        }

        let mut leftover = amount - allocated;
        // Hand out leftover units to the largest remainders first; ties go to the
        // lower index so the result is deterministic.
        remainders.sort_by(|a, b| match b.1.cmp(&a.1) {
            Ordering::Equal => a.0.cmp(&b.0),
            other => other,
        });
        let mut k = 0;
        while leftover > 0 {
            shares[remainders[k].0] += 1;
            leftover -= 1;
            k += 1;
        }

        shares
            .into_iter()
            .map(|s| Money { minor_units: sign * s, currency: self.currency })
            .collect()
    }

    fn ensure_same(&self, other: &Money) -> Result<(), MoneyError> {
        if self.currency != other.currency {
            Err(MoneyError::CurrencyMismatch)
        } else {
            Ok(())
        }
    }
}

fn round_to_int(value: f64, mode: Rounding) -> i64 {
    match mode {
        Rounding::Floor => value.floor() as i64,
        Rounding::Ceil => value.ceil() as i64,
        Rounding::Truncate => value.trunc() as i64,
        Rounding::HalfUp => {
            // Round half away from zero.
            let floor = value.floor();
            let frac = value - floor;
            if frac > 0.5 {
                (floor + 1.0) as i64
            } else if frac < 0.5 {
                floor as i64
            } else if value >= 0.0 {
                (floor + 1.0) as i64
            } else {
                floor as i64
            }
        }
        Rounding::HalfEven => {
            let rounded = value.round();
            // f64::round breaks ties away from zero; correct ties to even.
            if (value - value.trunc()).abs() == 0.5 {
                let lower = value.trunc();
                let lower_i = lower as i64;
                if lower_i % 2 == 0 {
                    lower_i
                } else if value >= 0.0 {
                    lower_i + 1
                } else {
                    lower_i - 1
                }
            } else {
                rounded as i64
            }
        }
    }
}

impl PartialEq for Money {
    fn eq(&self, other: &Self) -> bool {
        self.currency == other.currency && self.minor_units == other.minor_units
    }
}

impl Eq for Money {}

impl PartialOrd for Money {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        if self.currency != other.currency {
            None
        } else {
            Some(self.minor_units.cmp(&other.minor_units))
        }
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let subunit = self.currency.subunit();
        let negative = self.minor_units < 0;
        let magnitude = self.minor_units.unsigned_abs();
        let sign = if negative { "-" } else { "" };
        if self.currency.exponent() == 0 {
            write!(f, "{}{}{}", sign, self.currency.symbol(), magnitude)
        } else {
            let major = magnitude / subunit as u64;
            let minor = magnitude % subunit as u64;
            let width = self.currency.exponent() as usize;
            write!(
                f,
                "{}{}{}.{:0width$}",
                sign,
                self.currency.symbol(),
                major,
                minor,
                width = width
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_major_minor_builds_expected_minor_units() {
        let m = Money::from_major_minor(19, 99, Currency::USD).unwrap();
        assert_eq!(m.minor_units(), 1999);
        assert_eq!(m.to_string(), "$19.99");
    }

    #[test]
    fn rejects_out_of_range_minor() {
        assert_eq!(
            Money::from_major_minor(1, 100, Currency::USD),
            Err(MoneyError::InvalidMinor)
        );
    }

    #[test]
    fn negative_major_carries_sign() {
        let m = Money::from_major_minor(-5, 50, Currency::USD).unwrap();
        assert_eq!(m.minor_units(), -550);
        assert_eq!(m.to_string(), "-$5.50");
    }

    #[test]
    fn addition_is_exact() {
        let a = Money::from_minor(10, Currency::USD);
        let b = Money::from_minor(20, Currency::USD);
        assert_eq!(a.add(&b).unwrap().minor_units(), 30);
    }

    #[test]
    fn classic_floating_point_drift_is_avoided() {
        // 0.10 + 0.20 in binary float is not 0.30; in minor units it is exact.
        let dime = Money::from_minor(10, Currency::USD);
        let fifth = Money::from_minor(20, Currency::USD);
        let sum = dime.add(&fifth).unwrap();
        assert_eq!(sum, Money::from_minor(30, Currency::USD));
    }

    #[test]
    fn currency_mismatch_is_rejected() {
        let usd = Money::from_minor(100, Currency::USD);
        let eur = Money::from_minor(100, Currency::EUR);
        assert_eq!(usd.add(&eur), Err(MoneyError::CurrencyMismatch));
        assert_eq!(usd.partial_cmp(&eur), None);
    }

    #[test]
    fn subtraction_and_negation() {
        let a = Money::from_minor(500, Currency::USD);
        let b = Money::from_minor(150, Currency::USD);
        assert_eq!(a.sub(&b).unwrap().minor_units(), 350);
        assert_eq!(b.negate().minor_units(), -150);
        assert_eq!(b.negate().abs().minor_units(), 150);
    }

    #[test]
    fn integer_multiplication_is_exact() {
        let unit = Money::from_minor(133, Currency::USD);
        assert_eq!(unit.mul_int(3).minor_units(), 399);
    }

    #[test]
    fn mul_round_applies_tax_rate() {
        let price = Money::from_major_minor(19, 99, Currency::USD).unwrap();
        let tax = price.mul_round(0.0825, Rounding::HalfEven);
        // 1999 * 0.0825 = 164.9175 -> 165
        assert_eq!(tax.minor_units(), 165);
        assert_eq!(tax.to_string(), "$1.65");
    }

    #[test]
    fn bankers_rounding_breaks_ties_to_even() {
        // 2.5 -> 2, 3.5 -> 4, -2.5 -> -2
        assert_eq!(round_to_int(2.5, Rounding::HalfEven), 2);
        assert_eq!(round_to_int(3.5, Rounding::HalfEven), 4);
        assert_eq!(round_to_int(-2.5, Rounding::HalfEven), -2);
        assert_eq!(round_to_int(0.5, Rounding::HalfEven), 0);
        assert_eq!(round_to_int(1.5, Rounding::HalfEven), 2);
    }

    #[test]
    fn half_up_rounds_away_from_zero() {
        assert_eq!(round_to_int(2.5, Rounding::HalfUp), 3);
        assert_eq!(round_to_int(-2.5, Rounding::HalfUp), -3);
        assert_eq!(round_to_int(2.4, Rounding::HalfUp), 2);
    }

    #[test]
    fn directed_rounding_modes() {
        assert_eq!(round_to_int(2.1, Rounding::Floor), 2);
        assert_eq!(round_to_int(-2.1, Rounding::Floor), -3);
        assert_eq!(round_to_int(2.1, Rounding::Ceil), 3);
        assert_eq!(round_to_int(-2.1, Rounding::Ceil), -2);
        assert_eq!(round_to_int(2.9, Rounding::Truncate), 2);
        assert_eq!(round_to_int(-2.9, Rounding::Truncate), -2);
    }

    #[test]
    fn allocate_evenly_loses_no_cents() {
        let dollar = Money::from_minor(100, Currency::USD);
        let parts = dollar.allocate_evenly(3);
        let amounts: Vec<i64> = parts.iter().map(|m| m.minor_units()).collect();
        assert_eq!(amounts, vec![34, 33, 33]);
        assert_eq!(amounts.iter().sum::<i64>(), 100);
    }

    #[test]
    fn allocate_by_ratio_distributes_remainder() {
        // Split $1.00 in 1:1:1 already covered; try a weighted split.
        let total = Money::from_minor(1000, Currency::USD);
        let parts = total.allocate(&[3, 7]);
        let amounts: Vec<i64> = parts.iter().map(|m| m.minor_units()).collect();
        assert_eq!(amounts, vec![300, 700]);
        assert_eq!(amounts.iter().sum::<i64>(), 1000);
    }

    #[test]
    fn allocate_handles_indivisible_ratio() {
        // 5 cents in 1:1:1 -> 2, 2, 1 (sum 5)
        let m = Money::from_minor(5, Currency::USD);
        let parts = m.allocate_evenly(3);
        let amounts: Vec<i64> = parts.iter().map(|m| m.minor_units()).collect();
        assert_eq!(amounts.iter().sum::<i64>(), 5);
        assert_eq!(amounts, vec![2, 2, 1]);
    }

    #[test]
    fn allocate_negative_amount_preserves_total() {
        let m = Money::from_minor(-100, Currency::USD);
        let parts = m.allocate_evenly(3);
        let total: i64 = parts.iter().map(|p| p.minor_units()).sum();
        assert_eq!(total, -100);
    }

    #[test]
    fn zero_decimal_currency_formats_without_point() {
        let yen = Money::from_minor(1500, Currency::JPY);
        assert_eq!(yen.to_string(), "\u{a5}1500");
        assert_eq!(Currency::JPY.subunit(), 1);
    }

    #[test]
    fn three_decimal_currency_formats_with_three_places() {
        let bhd = Money::from_major_minor(2, 500, Currency::BHD).unwrap();
        assert_eq!(bhd.minor_units(), 2500);
        assert_eq!(bhd.to_string(), "BD2.500");
    }

    #[test]
    fn custom_currency_round_trips() {
        let btc = Currency::new("XBT", "\u{20bf}", 8);
        let m = Money::from_minor(150_000_000, btc);
        assert_eq!(m.to_string(), "\u{20bf}1.50000000");
    }

    #[test]
    fn ordering_within_currency() {
        let a = Money::from_minor(100, Currency::USD);
        let b = Money::from_minor(200, Currency::USD);
        assert!(a < b);
        assert!(b > a);
        assert_eq!(a, Money::from_minor(100, Currency::USD));
    }

    #[test]
    fn to_f64_reports_major_value() {
        let m = Money::from_major_minor(12, 34, Currency::USD).unwrap();
        assert!((m.to_f64() - 12.34).abs() < 1e-9);
    }
}
