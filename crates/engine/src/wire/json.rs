use std::collections::HashSet;

use super::{MAX_SAFE_INTEGER, Value};

const MAX_DEPTH: usize = 64;
const SMALL_OBJECT_FIELDS: usize = 8;

pub fn decode(bytes: &[u8], mut remaining: usize) -> Option<Value> {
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
            let mut fields: Vec<(String, Value)> = Vec::new();
            let mut keys: Option<HashSet<String>> = None;
            if !take(input, "}") {
                loop {
                    let key = read_string(input)?;
                    if fields.len() == SMALL_OBJECT_FIELDS {
                        keys = Some(fields.iter().map(|(name, _)| name.clone()).collect());
                    }
                    let duplicate = match &mut keys {
                        Some(keys) => !keys.insert(key.clone()),
                        None => fields.iter().any(|(name, _)| name == &key),
                    };
                    if duplicate || !take(input, ":") {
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
    let text = input.strip_prefix('"')?;
    for (index, byte) in text.bytes().enumerate() {
        match byte {
            b'"' => {
                *input = &text[index + 1..];
                return Some(text[..index].into());
            }
            b'\\' => break,
            0..=31 => return None,
            _ => {}
        }
    }
    let mut stream = serde_json::Deserializer::from_str(input).into_iter::<String>();
    let string = stream.next()?.ok()?;
    *input = &input[stream.byte_offset()..];
    Some(string)
}

fn read_integer(input: &mut &str) -> Option<i128> {
    let digits = input.strip_prefix('-').unwrap_or(input);
    let rest = digits.trim_start_matches(|character: char| character.is_ascii_digit());
    let count = digits.len() - rest.len();
    if !(1..=16).contains(&count) || (count > 1 && digits.starts_with('0')) {
        return None;
    }
    let integer = input[..input.len() - rest.len()].parse::<i128>().ok()?;
    *input = rest;
    (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER)
        .contains(&integer)
        .then_some(integer)
}

pub fn encode(value: &Value) -> Option<Vec<u8>> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_wire_strings_and_enforces_input_limits() {
        let value = Value::Object(vec![
            ("quote".into(), Value::String("\"\\\n한".into())),
            ("decimal".into(), Value::Decimal("1.25".into())),
        ]);
        let bytes = encode(&value).unwrap();
        assert_eq!(
            decode(&bytes, 3),
            Some(Value::Object(vec![
                ("quote".into(), Value::String("\"\\\n한".into())),
                ("decimal".into(), Value::String("1.25".into())),
            ]))
        );
        assert!(decode(&bytes, 2).is_none());
        assert_eq!(
            decode(br#""\uD83D\uDC4B""#, 1),
            Some(Value::String("👋".into()))
        );
        for input in [
            r#"{"name":1,"\u006eame":2}"#,
            r#""\uD83D""#,
            "1.25",
            "01",
            "9007199254740992",
        ] {
            assert!(decode(input.as_bytes(), 3).is_none(), "{input}");
        }
        let wide = r#"{"a":1,"b":1,"c":1,"d":1,"e":1,"f":1,"g":1,"h":1,"i":1}"#;
        assert!(decode(wide.as_bytes(), 10).is_some());
        let duplicate = format!(r#"{}, "\u0061": 2}}"#, &wide[..wide.len() - 1]);
        assert!(decode(duplicate.as_bytes(), 11).is_none());
        assert!(encode(&Value::Integer(MAX_SAFE_INTEGER + 1)).is_none());
    }
}
