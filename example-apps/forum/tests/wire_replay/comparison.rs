use std::collections::BTreeMap;

use engine::wire::{Decimal, Value};
use serde_json::Value as Json;

use super::wire;

#[derive(Clone, Default)]
pub(crate) struct Comparison {
    identities: BTreeMap<usize, String>,
    interrupted: bool,
}

impl Comparison {
    pub(crate) fn compare(
        &mut self,
        expected: &Json,
        actual: &Value,
        now: u64,
        unordered: &[(&str, &str)],
        step: &str,
    ) -> Result<(), String> {
        self.field(expected, actual, "", now, unordered, step)?;
        if !self.interrupted
            && self
                .identities
                .keys()
                .copied()
                .ne(1..=self.identities.len())
        {
            return Err("identity placeholders must first appear in consecutive steps".into());
        }
        Ok(())
    }

    pub(crate) fn interrupt(&mut self) {
        self.interrupted = true;
    }

    fn field(
        &mut self,
        expected: &Json,
        actual: &Value,
        path: &str,
        now: u64,
        unordered: &[(&str, &str)],
        step: &str,
    ) -> Result<(), String> {
        let matches = match (expected, actual) {
            (Json::Object(fields), Value::Object(values)) => {
                let mut differences = Vec::new();
                for (name, expected) in fields {
                    let nested = child(path, name);
                    let result = actual
                        .required_field(name)
                        .map_err(|error| format!("{nested}: {error}"))
                        .and_then(|actual| {
                            self.field(expected, actual, &nested, now, unordered, step)
                        });
                    if let Err(difference) = result {
                        differences.push(difference);
                    }
                }
                for (name, value) in values {
                    if !fields.contains_key(name) {
                        differences
                            .push(format!("{}: unexpected field {value:?}", child(path, name)));
                    }
                }
                return if differences.is_empty() {
                    Ok(())
                } else {
                    Err(differences.join("\n"))
                };
            }
            (Json::Array(expected), Value::List(actual)) if expected.len() == actual.len() => {
                if unordered.contains(&(step, path)) {
                    self.multiset(expected, actual, path, now, unordered, step)
                } else {
                    for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
                        self.field(
                            expected,
                            actual,
                            &child(path, &index.to_string()),
                            now,
                            unordered,
                            step,
                        )?;
                    }
                    true
                }
            }
            (Json::Number(expected), Value::Decimal(actual)) => {
                Decimal::parse(&expected.to_string())
                    .ok()
                    .is_some_and(|expected| expected.as_str() == actual)
            }
            (Json::String(text), Value::String(value)) if placeholder(text).is_some() => {
                self.identity(placeholder(text).unwrap(), value)
            }
            (Json::String(text), Value::Integer(time)) if text == "<date>" => {
                let expiry = now + 86_400_000;
                if path.ends_with("expiresAt") {
                    *time == i128::from(expiry)
                } else {
                    (i128::from(super::super::START)..=i128::from(now)).contains(time)
                }
            }
            (Json::String(text), Value::String(value)) => {
                let text = self.expand(text);
                text == *value || classification(path, &text, value)
            }
            _ => wire(expected) == *actual,
        };
        if matches {
            Ok(())
        } else {
            Err(format!("{path}: expected {expected}, got {actual:?}"))
        }
    }

    fn multiset(
        &mut self,
        expected: &[Json],
        actual: &[Value],
        path: &str,
        now: u64,
        unordered: &[(&str, &str)],
        step: &str,
    ) -> bool {
        let Some((first, rest)) = expected.split_first() else {
            return true;
        };
        for (index, value) in actual.iter().enumerate() {
            let mut candidate = self.clone();
            if candidate
                .field(
                    first,
                    value,
                    &child(path, &index.to_string()),
                    now,
                    unordered,
                    step,
                )
                .is_err()
            {
                continue;
            }
            let mut remaining = actual.to_vec();
            remaining.remove(index);
            if candidate.multiset(rest, &remaining, path, now, unordered, step) {
                *self = candidate;
                return true;
            }
        }
        false
    }

    fn identity(&mut self, number: usize, text: &str) -> bool {
        if !identity(text) {
            return false;
        }
        if let Some(known) = self.identities.get(&number) {
            return known == text;
        }
        if self.identities.values().any(|value| value == text) {
            return false;
        }
        self.identities.insert(number, text.into());
        true
    }

    fn expand(&self, text: &str) -> String {
        let mut rest = text;
        let mut output = String::new();
        while let Some((before, after)) = rest.split_once("uuid#") {
            output.push_str(before);
            let length = after.bytes().take_while(u8::is_ascii_digit).count();
            let (digits, next) = after.split_at(length);
            if let Some(value) = digits
                .parse()
                .ok()
                .and_then(|number: usize| self.identities.get(&number))
            {
                output.push_str(value);
            } else {
                output.push_str("uuid#");
                output.push_str(digits);
            }
            rest = next;
        }
        output.push_str(rest);
        output
    }
}

fn identity(text: &str) -> bool {
    text.rsplit_once('/').is_some_and(|(origin, id)| {
        origin.contains('.') && id.parse::<u64>().is_ok_and(|id| id > 0)
    }) || (text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

fn placeholder(text: &str) -> Option<usize> {
    text.strip_prefix("uuid#")?.parse().ok()
}

fn classification(path: &str, expected: &str, actual: &str) -> bool {
    path.ends_with("status")
        && matches!(
            (expected, actual),
            ("open", "Open") | ("upheld", "Upheld") | ("dismissed", "Dismissed")
        )
}

fn child(path: &str, field: &str) -> String {
    if path.is_empty() {
        field.into()
    } else {
        format!("{path}.{field}")
    }
}
