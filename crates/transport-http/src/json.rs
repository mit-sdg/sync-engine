use std::collections::HashSet;

use engine::wire::Value;
use serde_json::Number;

const MAX_DEPTH: usize = 64;
const MAX_EXPANSION: usize = 128;

pub(crate) fn decode(bytes: &[u8]) -> Option<Value> {
    let mut input = std::str::from_utf8(bytes).ok()?;
    let value = read_value(&mut input, 0)?;
    (whitespace(input).is_empty() && value.has_only_safe_integers()).then_some(value)
}

fn read_value(input: &mut &str, depth: usize) -> Option<Value> {
    *input = whitespace(input);
    match input.as_bytes().first()? {
        b'{' if depth < MAX_DEPTH => {
            *input = &input[1..];
            let mut fields = Vec::new();
            let mut keys = HashSet::new();
            if !take(input, "}") {
                loop {
                    let key = read_string(input)?;
                    if !keys.insert(key.clone()) || !take(input, ":") {
                        return None;
                    }
                    fields.push((key, read_value(input, depth + 1)?));
                    if take(input, "}") {
                        break;
                    }
                    if !take(input, ",") {
                        return None;
                    }
                }
            }
            Some(Value::Object(fields))
        }
        b'[' if depth < MAX_DEPTH => {
            *input = &input[1..];
            let mut values = Vec::new();
            if !take(input, "]") {
                loop {
                    values.push(read_value(input, depth + 1)?);
                    if take(input, "]") {
                        break;
                    }
                    if !take(input, ",") {
                        return None;
                    }
                }
            }
            Some(Value::List(values))
        }
        b'"' => read_string(input).map(Value::String),
        b't' if take(input, "true") => Some(Value::Bool(true)),
        b'f' if take(input, "false") => Some(Value::Bool(false)),
        b'n' if take(input, "null") => Some(Value::Null),
        b'-' | b'0'..=b'9' => {
            let end = input
                .find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | 'e' | 'E' | '.'))
                .unwrap_or(input.len());
            let (number, rest) = input.split_at(end);
            number.parse::<Number>().ok()?;
            *input = rest;
            read_number(number)
        }
        _ => None,
    }
}

fn whitespace(input: &str) -> &str {
    input.trim_start_matches([' ', '\t', '\r', '\n'])
}

fn take(input: &mut &str, prefix: &str) -> bool {
    if let Some(rest) = whitespace(input).strip_prefix(prefix) {
        *input = rest;
        true
    } else {
        false
    }
}

fn read_string(input: &mut &str) -> Option<String> {
    *input = whitespace(input);
    let mut stream = serde_json::Deserializer::from_str(input).into_iter::<String>();
    let string = stream.next()?.ok()?;
    *input = &input[stream.byte_offset()..];
    Some(string)
}

fn read_number(number: &str) -> Option<Value> {
    if !number.contains(['.', 'e', 'E']) {
        return number.parse().ok().map(Value::Integer);
    }
    let (mantissa, exponent) = match number.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<isize>().ok()?),
        None => (number, 0),
    };
    let mantissa = mantissa.strip_prefix('-').unwrap_or(mantissa);
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut digits = format!("{integer}{fraction}");
    let significant = digits.trim_start_matches('0');
    let point = isize::try_from(integer.len())
        .ok()?
        .checked_sub(isize::try_from(digits.len() - significant.len()).ok()?)?
        .checked_add(exponent)?;
    let length = significant.trim_end_matches('0').len();
    if length == 0 {
        return Some(Value::Integer(0));
    }
    digits.drain(..digits.len() - significant.len());
    digits.truncate(length);
    let mut plain = if number.starts_with('-') {
        String::from("-")
    } else {
        String::new()
    };
    let length = isize::try_from(length).ok()?;
    if point >= length {
        // An integral value with more than 16 significant positions is unsafe.
        if point > 16 {
            return None;
        }
        plain.push_str(&digits);
        plain.extend(std::iter::repeat_n(
            '0',
            usize::try_from(point - length).ok()?,
        ));
        plain.parse().ok().map(Value::Integer)
    } else {
        if point <= 0 {
            let zeros = point.unsigned_abs();
            if zeros > MAX_EXPANSION {
                return None;
            }
            plain.push_str("0.");
            plain.extend(std::iter::repeat_n('0', zeros));
            plain.push_str(&digits);
        } else {
            digits.insert(usize::try_from(point).ok()?, '.');
            plain.push_str(&digits);
        }
        Some(Value::Decimal(plain))
    }
}

pub(crate) fn encode(value: &Value) -> Option<Vec<u8>> {
    if !value.has_only_safe_integers() {
        return None;
    }
    let mut bytes = Vec::new();
    write_value(&mut bytes, value)?;
    Some(bytes)
}

fn write_value(bytes: &mut Vec<u8>, value: &Value) -> Option<()> {
    match value {
        Value::Null => bytes.extend(b"null"),
        Value::Bool(true) => bytes.extend(b"true"),
        Value::Bool(false) => bytes.extend(b"false"),
        Value::Integer(number) => serde_json::to_writer(bytes, number).ok()?,
        Value::Decimal(text) => {
            let number = text.parse::<Number>().ok()?;
            if !read_number(text)?.has_only_safe_integers() {
                return None;
            }
            serde_json::to_writer(bytes, &number).ok()?;
        }
        Value::String(text) => serde_json::to_writer(bytes, text).ok()?,
        Value::List(items) => {
            bytes.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    bytes.push(b',');
                }
                write_value(bytes, item)?;
            }
            bytes.push(b']');
        }
        Value::Object(fields) => {
            bytes.push(b'{');
            for (index, (key, value)) in fields.iter().enumerate() {
                if index > 0 {
                    bytes.push(b',');
                }
                serde_json::to_writer(&mut *bytes, key).ok()?;
                bytes.push(b':');
                write_value(bytes, value)?;
            }
            bytes.push(b'}');
        }
    }
    Some(())
}
