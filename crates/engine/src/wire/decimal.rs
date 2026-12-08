use super::{BadInput, Shape, Value, Wire, WireCx};

/// An exact decimal in normalized plain notation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Decimal(String);

impl Decimal {
    pub fn parse(text: &str) -> Result<Self, BadInput> {
        let (negative, digits) = match text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, text),
        };
        let (integer, fraction) = if let Some((integer, fraction)) = digits.split_once('.') {
            if fraction.is_empty() {
                return Err(BadInput::Expected("decimal"));
            }
            (integer, fraction)
        } else {
            (digits, "")
        };
        if integer.is_empty()
            || !integer
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Err(BadInput::Expected("decimal"));
        }
        let integer = integer.trim_start_matches('0');
        let fraction = fraction.trim_end_matches('0');
        let mut normalized = String::new();
        if negative && !(integer.is_empty() && fraction.is_empty()) {
            normalized.push('-');
        }
        normalized.push_str(if integer.is_empty() { "0" } else { integer });
        if !fraction.is_empty() {
            normalized.push('.');
            normalized.push_str(fraction);
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Wire for Decimal {
    fn shape() -> Shape {
        Shape::Decimal
    }

    fn encode(&self, _: &WireCx) -> Value {
        Value::Decimal(self.0.clone())
    }

    fn decode(value: &Value, _: &WireCx) -> Result<Self, BadInput> {
        match value {
            Value::Decimal(text) | Value::String(text) => Self::parse(text),
            Value::Integer(number) => Ok(Self(number.to_string())),
            _ => Err(BadInput::Expected("decimal")),
        }
    }
}
