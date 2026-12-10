use std::collections::{BTreeMap, HashSet};

use engine::{
    Reply,
    wire::{Decimal, MAX_SAFE_INTEGER, Shape, Value},
};
use serde_json::Value as Json;

#[path = "comparison.rs"]
mod comparison;
pub(super) use comparison::Comparison;

pub(super) fn wire(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::Bool(*value),
        Json::Number(value) => value
            .as_i64()
            .map(i128::from)
            .or_else(|| value.as_u64().map(i128::from))
            .map_or_else(|| Value::Decimal(value.to_string()), Value::Integer),
        Json::String(value) => Value::String(value.clone()),
        Json::Array(values) => Value::List(values.iter().map(wire).collect()),
        Json::Object(values) => Value::Object(
            values
                .iter()
                .map(|(key, value)| (key.clone(), wire(value)))
                .collect(),
        ),
    }
}

pub(super) fn check_numbers(json: &Json) -> Result<(), String> {
    match json {
        Json::Number(_) if safe_integer(json).is_none() => {
            Err(format!("expected a safe JSON integer, got {json}"))
        }
        Json::Array(values) => values.iter().try_for_each(check_numbers),
        Json::Object(fields) => fields.values().try_for_each(check_numbers),
        _ => Ok(()),
    }
}

fn safe_integer(json: &Json) -> Option<i128> {
    json.as_i64()
        .map(i128::from)
        .filter(|number| (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(number))
}

pub(super) fn wire_shaped(json: &Json, shape: &Shape) -> Result<Value, String> {
    match (json, shape) {
        (_, Shape::Any)
        | (Json::Null, Shape::Null | Shape::Nullable(_))
        | (Json::Bool(_), Shape::Boolean)
        | (Json::String(_), Shape::Text) => Ok(wire(json)),
        (_, Shape::Nullable(inner) | Shape::Optional(inner) | Shape::Credential(inner)) => {
            wire_shaped(json, inner)
        }
        (_, Shape::Integer | Shape::Time) => safe_integer(json)
            .filter(|number| *number >= 0 || *shape == Shape::Integer)
            .map(Value::Integer)
            .ok_or_else(|| format!("expected {shape:?}, got {json}")),
        (Json::String(value), Shape::Decimal) if Decimal::parse(value).is_ok() => {
            Ok(Value::Decimal(value.clone()))
        }
        (Json::String(value), Shape::Classification(members))
            if members.contains(&value.as_str()) =>
        {
            Ok(wire(json))
        }
        (Json::String(value), Shape::Identity(origins)) if identity_matches(value, origins) => {
            Ok(wire(json))
        }
        (Json::Array(values), Shape::List(item) | Shape::Set(item)) => {
            if matches!(shape, Shape::Set(_)) {
                let mut seen = HashSet::new();
                if values.iter().any(|value| !seen.insert(value.to_string())) {
                    return Err("duplicate set member".into());
                }
            }
            values
                .iter()
                .map(|value| wire_shaped(value, item))
                .collect::<Result<_, _>>()
                .map(Value::List)
        }
        (Json::Array(values), Shape::Tuple(items)) if values.len() == items.len() => values
            .iter()
            .zip(items)
            .map(|(value, shape)| wire_shaped(value, shape))
            .collect::<Result<_, _>>()
            .map(Value::List),
        (Json::Object(values), Shape::Row(fields)) => {
            for (name, field) in fields {
                if !matches!(field, Shape::Optional(_)) && !values.contains_key(*name) {
                    return Err(format!("missing answer field {name}"));
                }
            }
            values
                .iter()
                .map(|(key, value)| {
                    let (_, field) = fields
                        .iter()
                        .find(|(name, _)| *name == key)
                        .ok_or_else(|| format!("undeclared answer field {key}"))?;
                    let value =
                        wire_shaped(value, field).map_err(|error| format!("{key}: {error}"))?;
                    Ok((key.clone(), value))
                })
                .collect::<Result<_, _>>()
                .map(Value::Object)
        }
        (_, Shape::OneOf(items)) => items
            .iter()
            .find_map(|item| wire_shaped(json, item).ok())
            .ok_or_else(|| format!("expected {shape:?}, got {json}")),
        _ => Err(format!("expected {shape:?}, got {json}")),
    }
}

fn identity_matches(text: &str, origins: &[&str]) -> bool {
    text.rsplit_once('~').is_some_and(|(origin, number)| {
        !origin.is_empty()
            && !origin.contains(|character: char| {
                character.is_whitespace()
                    || character.is_control()
                    || matches!(character, '/' | '~')
            })
            && (origins.is_empty() || origins.contains(&origin))
            && !number.starts_with('0')
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && number.parse::<u64>().is_ok()
    })
}

#[test]
fn http_answers_check_declared_fields_and_set_members() {
    use serde_json::json;

    let shape = Shape::Row(vec![
        ("post", Shape::Identity(&["Posting.Posts"])),
        ("when", Shape::Time),
        (
            "note",
            Shape::Optional(Box::new(Shape::Nullable(Box::new(Shape::Text)))),
        ),
        ("names", Shape::Set(Box::new(Shape::Text))),
    ]);
    let valid = json!({"post":"Posting.Posts~2", "when":5, "names":["one","two"]});
    assert!(wire_shaped(&valid, &shape).is_ok());
    for (key, value) in [
        ("post", json!("Conversing.Nodes~2")),
        ("when", json!(-1)),
        ("when", json!(9007199254740992_i64)),
        ("note", json!(5)),
        ("names", json!(["one", "one"])),
        ("unknown", json!(true)),
    ] {
        let mut invalid = valid.clone();
        invalid[key] = value;
        assert!(wire_shaped(&invalid, &shape).is_err(), "{invalid}");
    }
    assert!(wire_shaped(&json!({"post":"Posting.Posts~2", "when":5}), &shape).is_err());
}

#[test]
fn http_decimal_answers_require_strings() {
    let shape = Shape::Row(vec![("priorities", Shape::List(Box::new(Shape::Decimal)))]);
    assert!(wire_shaped(&serde_json::json!({"priorities": [0.5]}), &shape).is_err());
    assert!(wire_shaped(&serde_json::json!({"priorities": [1]}), &shape).is_err());
    assert!(wire_shaped(&serde_json::json!({"priorities": ["1e2"]}), &shape).is_err());
    assert_eq!(
        wire_shaped(&serde_json::json!({"priorities": ["0.5"]}), &shape),
        Ok(engine::wire::object_from([(
            "priorities",
            Value::List(vec![Value::Decimal("0.5".into())])
        )])),
    );
}

pub(super) fn resolve(value: &Value, responses: &BTreeMap<&str, Value>) -> Result<Value, String> {
    match value {
        Value::List(values) => values
            .iter()
            .map(|value| resolve(value, responses))
            .collect::<Result<_, _>>()
            .map(Value::List),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| Ok((key.clone(), resolve(value, responses)?)))
            .collect::<Result<_, _>>()
            .map(Value::Object),
        Value::String(text) => {
            if let Some(reference) = text.strip_prefix('$').and_then(reference)
                && reference.len() + 1 == text.len()
            {
                return lookup(reference, responses).cloned();
            }
            let mut output = String::new();
            let mut rest = text.as_str();
            while let Some((before, after)) = rest.split_once('$') {
                output.push_str(before);
                if let Some(reference) = reference(after) {
                    match lookup(reference, responses)? {
                        Value::String(value) => output.push_str(value),
                        _ => {
                            return Err(format!(
                                "embedded reference ${reference} does not name text"
                            ));
                        }
                    }
                    rest = &after[reference.len()..];
                } else {
                    output.push('$');
                    rest = after;
                }
            }
            output.push_str(rest);
            Ok(Value::String(output))
        }
        _ => Ok(value.clone()),
    }
}

fn word(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        .count()
}

fn reference(text: &str) -> Option<&str> {
    let first = word(text);
    if first == 0 {
        return None;
    }
    let mut end = first;
    while let Some(field) = text[end..].strip_prefix('.') {
        let length = word(field);
        if length == 0 {
            break;
        }
        end += 1 + length;
    }
    (end != first).then(|| &text[..end])
}

fn lookup<'a>(reference: &str, responses: &'a BTreeMap<&str, Value>) -> Result<&'a Value, String> {
    let mut parts = reference.split('.');
    let mut found = parts.next().and_then(|id| responses.get(id));
    for part in parts {
        found = found.and_then(|value| match value {
            Value::List(values) => part
                .parse::<usize>()
                .ok()
                .and_then(|index| values.get(index)),
            _ => value.field(part).ok().flatten(),
        });
    }
    found.ok_or_else(|| format!("unresolved reference ${reference}"))
}

pub(super) fn reply(reply: Reply<Value, &str>) -> Result<Value, String> {
    match reply {
        Reply::Answered(answer) => Ok(answer),
        Reply::Failed(code) | Reply::CommittedError(code) => {
            let error = if code == "BadInput" {
                "INVALID_INPUT".into()
            } else {
                let mut error = String::new();
                for (index, letter) in code.chars().enumerate() {
                    if index != 0 && letter.is_ascii_uppercase() {
                        error.push('_');
                    }
                    error.push(letter.to_ascii_uppercase());
                }
                error
            };
            Ok(Value::Object(vec![("error".into(), Value::String(error))]))
        }
        Reply::Faulted(trace) => Err(format!("app fault {trace:?}")),
    }
}

pub(super) fn adapt_input(body: Value, forum: &str) -> Result<Value, String> {
    let Value::Object(fields) = body else {
        return Ok(body);
    };
    let fields = fields
        .into_iter()
        .map(|(field, value)| {
            let value = match (&*field, &value) {
                ("scope" | "context", Value::String(text)) if text == "forum" => {
                    Value::String(forum.into())
                }
                (_, Value::String(text)) if ghost_number(text).is_some() => {
                    let kind = match field.as_str() {
                        "user" => "Authenticating.Users",
                        "parent" => "Conversing.Nodes",
                        "scope" => "Conversing.Conversations",
                        "post" | "item" | "target" | "question" | "answer" => "Posting.Posts",
                        "category" => "Categorizing.Categories",
                        "tag" => "Tagging.Tags",
                        _ => return Err(format!("no ghost identity kind for {field}")),
                    };
                    let id = ghost_number(text).unwrap();
                    Value::String(format!("{kind}~{id}"))
                }
                _ => value,
            };
            Ok((field, value))
        })
        .collect::<Result<_, _>>()?;
    Ok(Value::Object(fields))
}

fn ghost_number(text: &str) -> Option<u64> {
    let offset = match text {
        "00000000-0000-4000-8000-00000000dead" => 1,
        "00000000-0000-7000-8000-00000000dead" => 2,
        "x-none" => 3,
        "x-bare" => 4,
        "x-recovery" => 5,
        "x1" => 6,
        "no-such-category" => 7,
        "no-such-tag" => 8,
        "no-such-post" => 9,
        _ => return None,
    };
    Some(u64::MAX - offset)
}
