use std::collections::HashSet;

use engine::wire::{MAX_SAFE_INTEGER, Value};

const MAX_DEPTH: usize = 64;

pub(crate) fn decode(bytes: &[u8], mut remaining: usize) -> Option<Value> {
    let mut input = std::str::from_utf8(bytes).ok()?;
    let value = read_value(&mut input, 0, &mut remaining)?;
    (whitespace(input).is_empty()).then_some(value)
}

fn read_value(input: &mut &str, depth: usize, remaining: &mut usize) -> Option<Value> {
    *remaining = remaining.checked_sub(1)?;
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
                    fields.push((key, read_value(input, depth + 1, remaining)?));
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
                    values.push(read_value(input, depth + 1, remaining)?);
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
        b'-' | b'0'..=b'9' => read_integer(input).map(Value::Integer),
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

fn read_integer(input: &mut &str) -> Option<i128> {
    let negative = input.starts_with('-');
    if negative {
        *input = &input[1..];
    }
    let integer = digits(input)?;
    if integer.starts_with('0') && integer.len() > 1 {
        return None;
    }
    let fraction = if let Some(rest) = input.strip_prefix('.') {
        *input = rest;
        digits(input)?
    } else {
        ""
    };
    let exponent = if let Some(rest) = input.strip_prefix(['e', 'E']) {
        let negative = rest.starts_with('-');
        *input = rest.strip_prefix(['+', '-']).unwrap_or(rest);
        let exponent: i64 = digits(input)?.parse().ok()?;
        if negative { -exponent } else { exponent }
    } else {
        0
    };

    let significant = integer
        .bytes()
        .chain(fraction.bytes())
        .skip_while(|&b| b == b'0');
    let length = significant.clone().count();
    if length == 0 {
        return Some(0);
    }
    let places = exponent.checked_sub(i64::try_from(fraction.len()).ok()?)?;
    let length = i64::try_from(length).ok()?;
    let expanded = length.checked_add(places)?;
    if !(1..=16).contains(&expanded) {
        return None;
    }
    // Check the integral value without expanding exponent notation.
    let mut number = 0;
    for (position, digit) in significant.enumerate() {
        if i64::try_from(position).ok()? < expanded {
            number = number * 10 + i128::from(digit - b'0');
        } else if digit != b'0' {
            return None;
        }
    }
    number *= 10_i128.pow(u32::try_from(places.max(0)).ok()?);
    (number <= MAX_SAFE_INTEGER).then_some(if negative { -number } else { number })
}

fn digits<'a>(input: &mut &'a str) -> Option<&'a str> {
    let end = input.bytes().take_while(u8::is_ascii_digit).count();
    let (digits, rest) = input.split_at(end);
    *input = rest;
    (!digits.is_empty()).then_some(digits)
}

pub(crate) fn encode(value: &Value) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    write_value(&mut bytes, value)?;
    Some(bytes)
}

fn write_value(bytes: &mut Vec<u8>, value: &Value) -> Option<()> {
    match value {
        Value::Null => bytes.extend(b"null"),
        Value::Bool(true) => bytes.extend(b"true"),
        Value::Bool(false) => bytes.extend(b"false"),
        Value::Integer(number) if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(number) => {
            serde_json::to_writer(bytes, number).ok()?;
        }
        Value::Integer(_) => return None,
        Value::Decimal(text) | Value::String(text) => serde_json::to_writer(bytes, text).ok()?,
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
