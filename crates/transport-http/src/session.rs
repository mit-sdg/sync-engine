use std::fmt::Write;

use engine::{
    Code,
    wire::{MAX_SAFE_INTEGER, Shape, Value},
};
use hyper::{
    HeaderMap,
    header::{COOKIE, HeaderValue},
};

use crate::SessionCookie;

const MAX_COOKIE_BYTES: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token {
    Text,
    Bytes,
}

impl Token {
    pub fn from_shape(shape: &Shape) -> Option<Self> {
        match shape {
            Shape::Text => Some(Self::Text),
            Shape::List(inner) if **inner == Shape::Integer => Some(Self::Bytes),
            _ => None,
        }
    }
}

enum Missing {
    Reject,
    Omit,
    Null,
}

pub(crate) struct InputCookie {
    token: Token,
    missing: Missing,
}

impl InputCookie {
    pub fn from_shape(shape: &Shape, issuer: Option<Token>) -> Option<Self> {
        let missing = match shape {
            Shape::Optional(_) => Missing::Omit,
            Shape::Nullable(_) => Missing::Null,
            _ => Missing::Reject,
        };
        let token = Token::from_shape(required_shape(shape))?;
        issuer
            .is_none_or(|issuer| issuer == token)
            .then_some(Self { token, missing })
    }
}

fn required_shape(mut shape: &Shape) -> &Shape {
    while let Shape::Optional(inner) | Shape::Nullable(inner) = shape {
        shape = inner;
    }
    shape
}

pub(crate) fn inject(
    binding: &SessionCookie,
    policy: &InputCookie,
    headers: &HeaderMap,
    value: &mut Value,
) -> Result<(), Code> {
    let Value::Object(fields) = value else {
        return Err("BadInput");
    };
    if fields.iter().any(|(name, _)| name == binding.input) {
        return Err("BadInput");
    }
    let mut token = None;
    for header in headers.get_all(COOKIE) {
        let header = header.to_str().map_err(|_| "BadInput")?;
        for pair in header.split(';') {
            if let Some((name, value)) = pair.trim().split_once('=')
                && name == binding.name
                && token.replace(value).is_some()
            {
                return Err("BadInput");
            }
        }
    }
    if let Some(token) = token {
        let token = decode_token(token, policy.token).ok_or("Unauthorized")?;
        fields.push((binding.input.into(), token));
    } else {
        match policy.missing {
            Missing::Reject => return Err("Unauthorized"),
            Missing::Omit => {}
            Missing::Null => fields.push((binding.input.into(), Value::Null)),
        }
    }
    Ok(())
}

pub(crate) fn issue(
    binding: &SessionCookie,
    answer: &mut Value,
    now: u64,
    cross_origin: bool,
) -> Option<HeaderValue> {
    let Value::Integer(expiry) = answer.required_field(binding.expiry).ok()? else {
        return None;
    };
    if *expiry > MAX_SAFE_INTEGER {
        return None;
    }
    let expiry = u64::try_from(*expiry).ok()?;
    let token = encode_token(answer.required_field(binding.token).ok()?)?;
    let max_age = expiry.saturating_sub(now).div_ceil(1000);
    let Value::Object(fields) = answer else {
        return None;
    };
    fields.retain(|(name, _)| name != binding.token && name != binding.expiry);
    cookie(binding, &token, max_age, cross_origin)
}

pub(crate) fn clear(binding: &SessionCookie, cross_origin: bool) -> Option<HeaderValue> {
    cookie(binding, "", 0, cross_origin)
}

fn cookie(
    binding: &SessionCookie,
    token: &str,
    max_age: u64,
    cross_origin: bool,
) -> Option<HeaderValue> {
    let same_site = if cross_origin { "None" } else { "Strict" };
    let name = binding.name;
    let mut value = HeaderValue::from_str(&format!(
        "{name}={token}; Max-Age={max_age}; Path=/; Secure; HttpOnly; SameSite={same_site}"
    ))
    .ok()?;
    if value.as_bytes().len() > MAX_COOKIE_BYTES {
        return None;
    }
    value.set_sensitive(true);
    Some(value)
}

fn cookie_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| matches!(b, 0x21 | 0x23..=0x2b | 0x2d..=0x3a | 0x3c..=0x5b | 0x5d..=0x7e))
}

fn encode_token(token: &Value) -> Option<String> {
    match token {
        Value::String(token) if token.len() <= MAX_COOKIE_BYTES && cookie_token(token) => {
            Some(token.clone())
        }
        Value::List(bytes) if !bytes.is_empty() && bytes.len() <= MAX_COOKIE_BYTES / 2 => {
            let mut token = String::with_capacity(bytes.len() * 2);
            for byte in bytes {
                let Value::Integer(byte) = byte else {
                    return None;
                };
                write!(token, "{:02x}", u8::try_from(*byte).ok()?).ok()?;
            }
            Some(token)
        }
        _ => None,
    }
}

fn decode_token(token: &str, kind: Token) -> Option<Value> {
    if !cookie_token(token) {
        return None;
    }
    if kind == Token::Text {
        return Some(Value::String(token.into()));
    }
    let (pairs, remainder) = token.as_bytes().as_chunks::<2>();
    if !remainder.is_empty() || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    pairs
        .iter()
        .map(|pair| {
            let pair = std::str::from_utf8(pair).ok()?;
            let byte = u8::from_str_radix(pair, 16).ok()?;
            Some(Value::Integer(byte.into()))
        })
        .collect::<Option<Vec<_>>>()
        .map(Value::List)
}
