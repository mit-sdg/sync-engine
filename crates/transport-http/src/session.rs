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

pub(crate) enum InputCookie {
    Reject,
    Omit,
    Null,
}

impl InputCookie {
    pub fn from_shape(shape: &Shape) -> Option<Self> {
        let missing = match shape {
            Shape::Credential(inner) => return Self::from_shape(inner),
            Shape::Optional(_) => Self::Omit,
            Shape::Nullable(_) => Self::Null,
            _ => Self::Reject,
        };
        is_text(required_shape(shape)).then_some(missing)
    }
}

pub(crate) fn is_text(mut shape: &Shape) -> bool {
    while let Shape::Credential(inner) = shape {
        shape = inner;
    }
    matches!(shape, Shape::Text)
}

fn required_shape(mut shape: &Shape) -> &Shape {
    while let Shape::Optional(inner) | Shape::Nullable(inner) | Shape::Credential(inner) = shape {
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
        for pair in header.as_bytes().split(|&byte| byte == b';') {
            let mut parts = pair.trim_ascii().splitn(2, |&byte| byte == b'=');
            if parts.next() == Some(binding.name.as_bytes())
                && let Some(value) = parts
                    .next()
                    .and_then(|bytes| std::str::from_utf8(bytes).ok())
                && cookie_token(value)
                && token.replace(value).is_some()
            {
                return Err("BadInput");
            }
        }
    }
    if let Some(token) = token {
        fields.push((binding.input.into(), Value::String(token.into())));
    } else {
        match policy {
            InputCookie::Reject => return Err("Unauthorized"),
            InputCookie::Omit => {}
            InputCookie::Null => fields.push((binding.input.into(), Value::Null)),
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
    let Value::String(token) = answer.required_field(binding.token).ok()? else {
        return None;
    };
    if token.len() > MAX_COOKIE_BYTES || !cookie_token(token) {
        return None;
    }
    let max_age = expiry.saturating_sub(now).div_ceil(1000);
    let issued = cookie(binding, token, max_age, cross_origin)?;
    let Value::Object(fields) = answer else {
        return None;
    };
    fields.retain(|(name, _)| name != binding.token && name != binding.expiry);
    Some(issued)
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
