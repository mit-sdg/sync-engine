//! Capabilities that compositions ask of values.

use crate::{Fault, Time, application::NotFound};

/// A value that a composition can test as a condition.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used as a composition condition",
    label = "this value type must implement engine::Condition"
)]
pub trait Condition {
    fn holds(&self) -> bool;
}

impl Condition for bool {
    fn holds(&self) -> bool {
        *self
    }
}

/// A value that accepts a composition literal of the given kind.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be made from a composition literal of type `{Literal}`",
    label = "this value type must implement engine::FromLiteral<{Literal}>"
)]
pub trait FromLiteral<Literal>: Sized {
    fn from_literal(literal: Literal) -> Option<Self>;
}

/// A number produced by a literal or by counting list elements.
pub enum Number {
    Literal(&'static str),
    Count(usize),
}

/// A value that accepts numbers from compositions.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot receive a composition number",
    label = "this value type must implement engine::FromNumber to use a numeric literal or count"
)]
pub trait FromNumber: Sized {
    /// Inclusive maximum for unsigned integer literals, if checked at build time.
    const MAX_UNSIGNED_LITERAL: Option<u128> = None;

    fn from_number(number: Number) -> Option<Self>;
}

impl FromNumber for usize {
    const MAX_UNSIGNED_LITERAL: Option<u128> = Some(usize::MAX as u128);

    fn from_number(number: Number) -> Option<Self> {
        match number {
            Number::Literal(spelling) => spelling.parse().ok(),
            Number::Count(count) => Some(count),
        }
    }
}

impl FromNumber for Time {
    const MAX_UNSIGNED_LITERAL: Option<u128> = Some(u64::MAX as u128);

    fn from_number(number: Number) -> Option<Self> {
        match number {
            Number::Literal(spelling) => spelling.parse().ok().map(Self),
            Number::Count(count) => u64::try_from(count).ok().map(Self),
        }
    }
}

impl FromLiteral<bool> for bool {
    fn from_literal(literal: bool) -> Option<Self> {
        Some(literal)
    }
}

impl FromLiteral<&str> for String {
    fn from_literal(literal: &str) -> Option<Self> {
        Some(literal.into())
    }
}

/// A value that can represent the current instant of a flow.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot receive the current time from composition now",
    label = "this value type must implement engine::FromClock"
)]
pub trait FromClock {
    fn from_clock(now: Time) -> Self;
}

impl FromClock for Time {
    fn from_clock(now: Time) -> Self {
        now
    }
}

/// A value that can supply a limit or offset in a view.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used as a composition limit or offset",
    label = "this value type must implement engine::PageBound"
)]
pub trait PageBound {
    fn page_bound(&self) -> Option<usize>;
}

impl PageBound for usize {
    fn page_bound(&self) -> Option<usize> {
        Some(*self)
    }
}

/// A value that can sum a list of values of its own type.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used with composition sum",
    label = "this value type must implement engine::Sum"
)]
pub trait Sum: Sized {
    fn sum(items: impl Iterator<Item = Self>) -> Option<Self>;
}

impl Sum for usize {
    fn sum(mut items: impl Iterator<Item = Self>) -> Option<Self> {
        items.try_fold(0, usize::checked_add)
    }
}

pub fn literal<T: FromLiteral<L>, L>(value: L) -> Result<T, NotFound> {
    T::from_literal(value)
        .ok_or_else(|| Fault::execution("composition literal was rejected").into())
}

pub const fn number_fits<T: FromNumber>(spelling: &str) -> bool {
    let Some(max) = T::MAX_UNSIGNED_LITERAL else {
        return true;
    };
    let mut value = 0;
    let mut index = 0;
    let bytes = spelling.as_bytes();
    while index < bytes.len() {
        let digit = bytes[index];
        if !digit.is_ascii_digit() {
            return false;
        }
        let digit = (digit - b'0') as u128;
        if digit > max || value > (max - digit) / 10 {
            return false;
        }
        value = value * 10 + digit;
        index += 1;
    }
    !bytes.is_empty()
}

pub fn number<T: FromNumber>(value: Number) -> Result<T, NotFound> {
    T::from_number(value).ok_or_else(|| Fault::execution("composition number was rejected").into())
}

pub fn sum<T: Sum>(items: Vec<T>) -> Result<T, NotFound> {
    T::sum(items.into_iter()).ok_or_else(|| Fault::execution("composition sum failed").into())
}

pub fn page_bound(value: &impl PageBound) -> Result<usize, NotFound> {
    value
        .page_bound()
        .ok_or_else(|| Fault::execution("composition limit or offset was rejected").into())
}
