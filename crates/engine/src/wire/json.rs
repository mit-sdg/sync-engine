use std::collections::HashSet;
use std::io::{self, Write};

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
    encode_limited(value, usize::MAX)
}

/// Encodes a wire value within a byte limit.
pub fn encode_limited(value: &Value, limit: usize) -> Option<Vec<u8>> {
    encode_with(value, Encoding::Wire, limit)
}

/// Encodes journal values without losing decimal or integer variants.
pub fn encode_exact(value: &Value) -> Option<Vec<u8>> {
    encode_exact_limited(value, usize::MAX)
}

/// Encodes journal values within a byte limit.
pub fn encode_exact_limited(value: &Value, limit: usize) -> Option<Vec<u8>> {
    encode_with(value, Encoding::Journal, limit)
}

/// Encodes inspected journal values with one extra level for the dump envelope.
pub fn encode_dump(value: &Value) -> Option<Vec<u8>> {
    encode_with(value, Encoding::Dump, usize::MAX)
}

/// Decodes journal values, including escaped objects and tagged numbers.
pub fn decode_exact(bytes: &[u8], remaining: usize) -> Option<Value> {
    let mut value = decode(bytes, remaining)?;
    restore_exact(&mut value)?;
    Some(value)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Wire,
    Journal,
    Dump,
}

fn encode_with(value: &Value, encoding: Encoding, limit: usize) -> Option<Vec<u8>> {
    let mut output = Output {
        bytes: Vec::new(),
        limit,
    };
    encoding.write(&mut output, value, 0)?;
    Some(output.bytes)
}

struct Output {
    bytes: Vec<u8>,
    limit: usize,
}

impl Output {
    fn remaining(&self) -> usize {
        self.limit - self.bytes.len()
    }

    fn append(&mut self, bytes: &[u8]) -> Option<()> {
        if bytes.len() > self.remaining() {
            return None;
        }
        self.bytes.extend_from_slice(bytes);
        Some(())
    }

    fn text(&mut self, text: &str) -> Option<()> {
        if text.len().saturating_add(2) > self.remaining() {
            return None;
        }
        serde_json::to_writer(self, text).ok()
    }
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.append(bytes).ok_or(io::ErrorKind::WriteZero)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn tagged(fields: &[(String, Value)]) -> bool {
    matches!(fields, [(key, _)] if matches!(key.as_str(), "$decimal" | "$integer" | "$object"))
}

fn restore_exact(value: &mut Value) -> Option<()> {
    match value {
        Value::List(items) => {
            for item in items {
                restore_exact(item)?;
            }
        }
        Value::Object(fields) if tagged(fields) => {
            let (tag, inner) = fields.pop()?;
            *value = match (tag.as_str(), inner) {
                ("$decimal", Value::String(text)) => Value::Decimal(text),
                ("$integer", Value::String(text)) => {
                    let number: i128 = text.parse().ok()?;
                    if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&number)
                        || number.to_string() != text
                    {
                        return None;
                    }
                    Value::Integer(number)
                }
                ("$object", Value::Object(mut inner)) if tagged(&inner) => {
                    restore_fields(&mut inner)?;
                    Value::Object(inner)
                }
                _ => return None,
            };
        }
        Value::Object(fields) => restore_fields(fields)?,
        _ => {}
    }
    Some(())
}

fn restore_fields(fields: &mut [(String, Value)]) -> Option<()> {
    for (_, value) in fields {
        restore_exact(value)?;
    }
    Some(())
}

impl Encoding {
    fn max_depth(self) -> usize {
        MAX_DEPTH + usize::from(self == Self::Dump)
    }

    fn write(self, bytes: &mut Output, value: &Value, depth: usize) -> Option<()> {
        match value {
            Value::Null => bytes.append(b"null")?,
            Value::Bool(true) => bytes.append(b"true")?,
            Value::Bool(false) => bytes.append(b"false")?,
            Value::Integer(number) if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(number) => {
                serde_json::to_writer(bytes, number).ok()?;
            }
            Value::Integer(number) if self != Self::Wire => {
                self.write_tag(bytes, "$integer", &number.to_string(), depth)?;
            }
            Value::Integer(_) => return None,
            Value::Decimal(text) if self != Self::Wire => {
                self.write_tag(bytes, "$decimal", text, depth)?;
            }
            Value::Decimal(text) | Value::String(text) => bytes.text(text)?,
            Value::List(items) => {
                if depth >= self.max_depth() {
                    return None;
                }
                bytes.append(b"[")?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        bytes.append(b",")?;
                    }
                    self.write(bytes, item, depth + 1)?;
                }
                bytes.append(b"]")?;
            }
            Value::Object(fields) if self != Self::Wire && tagged(fields) => {
                if depth >= self.max_depth() {
                    return None;
                }
                bytes.append(br#"{"$object":"#)?;
                self.write_object(bytes, fields, depth + 1)?;
                bytes.append(b"}")?;
            }
            Value::Object(fields) => self.write_object(bytes, fields, depth)?,
        }
        Some(())
    }

    fn write_object(
        self,
        bytes: &mut Output,
        fields: &[(String, Value)],
        depth: usize,
    ) -> Option<()> {
        if depth >= self.max_depth() || fields.len() > bytes.remaining() {
            return None;
        }
        let mut keys =
            (fields.len() > SMALL_OBJECT_FIELDS).then(|| HashSet::with_capacity(fields.len()));
        bytes.append(b"{")?;
        for (index, (key, value)) in fields.iter().enumerate() {
            let duplicate = match &mut keys {
                Some(keys) => !keys.insert(key),
                None => fields[..index].iter().any(|(earlier, _)| earlier == key),
            };
            if duplicate {
                return None;
            }
            if index > 0 {
                bytes.append(b",")?;
            }
            bytes.text(key)?;
            bytes.append(b":")?;
            self.write(bytes, value, depth + 1)?;
        }
        bytes.append(b"}")?;
        Some(())
    }

    fn write_tag(self, bytes: &mut Output, tag: &str, text: &str, depth: usize) -> Option<()> {
        if depth >= self.max_depth() {
            return None;
        }
        bytes.append(b"{")?;
        bytes.text(tag)?;
        bytes.append(b":")?;
        bytes.text(text)?;
        bytes.append(b"}")?;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_wire_encoding_counts_escaped_bytes_and_stops_at_the_limit() {
        let answer = Value::List(vec![Value::String("\\n".into()), Value::Null]);
        let encoded = encode(&answer).unwrap();
        assert_eq!(
            encode_limited(&answer, encoded.len()),
            Some(encoded.clone())
        );
        assert_eq!(encode_limited(&answer, encoded.len() - 1), None);

        let mut output = Output {
            bytes: Vec::new(),
            limit: 8,
        };
        let large = Value::List(vec![Value::Null; 10_000]);
        assert!(Encoding::Wire.write(&mut output, &large, 0).is_none());
        assert_eq!(output.bytes, b"[null,");
    }

    #[test]
    fn writer_enforces_depth_and_rejects_duplicate_keys() {
        for size in [2, SMALL_OBJECT_FIELDS + 1] {
            let mut fields = (0..size)
                .map(|i| (i.to_string(), Value::Null))
                .collect::<Vec<_>>();
            fields[size - 1].0 = "0".into();
            let value = Value::Object(fields);
            assert!(encode(&value).is_none());
            assert!(encode_exact(&value).is_none());
        }
        let lists = |count, value| (0..count).fold(value, |value, _| Value::List(vec![value]));
        let deepest = lists(MAX_DEPTH, Value::Null);
        assert!(encode_exact(&deepest).is_some());
        assert!(encode(&lists(MAX_DEPTH + 1, Value::Null)).is_none());
        assert!(encode_exact(&lists(MAX_DEPTH, Value::Decimal("1.25".into()))).is_none());
    }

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
