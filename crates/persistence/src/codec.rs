mod schema;

use engine::{
    TraceId,
    persistence::{Change, ChangeSet, JournalError, SchemaDescription, Snapshot},
    wire::{MAX_SAFE_INTEGER, Value, json, object_from},
};

use Value::{Bool, Integer, List, String as Text};

pub(crate) type StoreId = [u8; 16];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Log,
    Snapshot,
}

pub(crate) struct Header {
    pub id: StoreId,
    pub schema: SchemaDescription,
}

pub(crate) fn header_value(id: StoreId, kind: Kind, schema: &SchemaDescription) -> Value {
    let kind = match kind {
        Kind::Log => "log",
        Kind::Snapshot => "snapshot",
    };
    object_from([
        ("version", Integer(1)),
        ("kind", Text(kind.into())),
        (
            "store",
            Text(id.iter().map(|byte| format!("{byte:02x}")).collect()),
        ),
        ("schema", schema::encode(schema)),
    ])
}

pub(crate) fn header(value: &Value, kind: Kind) -> Result<Header, &'static str> {
    if field(value, "version") != Some(&Integer(1)) {
        return Err("unsupported journal format version");
    }
    let expected = match kind {
        Kind::Log => "log",
        Kind::Snapshot => "snapshot",
    };
    let decode = || {
        if text(field(value, "kind")?)? != expected {
            return None;
        }
        let store = text(field(value, "store")?)?.as_bytes();
        let mut id = [0; 16];
        if store.len() != id.len() * 2 {
            return None;
        }
        for (byte, hex) in id.iter_mut().zip(store.as_chunks::<2>().0) {
            *byte = u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
        }
        Some(Header {
            id,
            schema: schema::decode(field(value, "schema")?)?,
        })
    };
    decode().ok_or("invalid journal header")
}

pub(crate) fn encode(value: &Value) -> Result<Vec<u8>, JournalError> {
    let bytes = json::encode(value).ok_or(JournalError::Encoding)?;
    // Apply the reader's nesting and duplicate-key checks before committing.
    decode(&bytes).ok_or(JournalError::Encoding)?;
    Ok(bytes)
}

pub(crate) fn decode(bytes: &[u8]) -> Option<Value> {
    json::decode(bytes, bytes.len())
}

pub(crate) fn commit_value(commit: &ChangeSet, checkpoint: Option<&Snapshot>) -> Value {
    let mut fields = vec![
        ("request", Text(commit.request.clone())),
        ("time", number(commit.now)),
        ("trace", number(commit.trace.0)),
        ("changes", changes_value(&commit.changes)),
    ];
    if let Some(snapshot) = checkpoint {
        fields.push(("checkpoint", changes_value(&snapshot.state)));
    }
    object_from(fields)
}

pub(crate) fn commit(value: Value) -> Option<(ChangeSet, Option<Snapshot>)> {
    let Value::Object(mut fields) = value else {
        return None;
    };
    let checkpoint = match take_field(&mut fields, "checkpoint") {
        Some(data) => Some(Snapshot {
            state: changes(data)?,
        }),
        None => None,
    };
    Some((
        ChangeSet {
            request: into_text(take_field(&mut fields, "request")?)?,
            now: unsigned(&take_field(&mut fields, "time")?)?,
            trace: TraceId(unsigned(&take_field(&mut fields, "trace")?)?),
            changes: changes(take_field(&mut fields, "changes")?)?,
        },
        checkpoint,
    ))
}

pub(crate) fn snapshot_value(snapshot: &Snapshot, trace: TraceId) -> Value {
    object_from([
        ("trace", number(trace.0)),
        ("state", changes_value(&snapshot.state)),
    ])
}

pub(crate) fn snapshot(value: Value) -> Option<(Snapshot, TraceId)> {
    let Value::Object(mut fields) = value else {
        return None;
    };
    Some((
        Snapshot {
            state: changes(take_field(&mut fields, "state")?)?,
        },
        TraceId(unsigned(&take_field(&mut fields, "trace")?)?),
    ))
}

pub(crate) fn changes_value(changes: &[Change]) -> Value {
    list(changes, |change| match change {
        Change::Counter { block, last } => {
            object_from([("block", Text(block.clone())), ("counter", number(*last))])
        }
        Change::Row { block, id, value } => entry(block, ("id", Text(id.clone())), value),
        Change::Singleton { block, value } => entry(block, ("singleton", Bool(true)), value),
        Change::Order { block, members } => object_from([
            ("block", Text(block.clone())),
            ("order", list(members, |member| Text(member.clone()))),
        ]),
    })
}

fn entry(block: &str, target: (&str, Value), value: &Option<Value>) -> Value {
    let mut fields = vec![("block", Text(block.into())), target];
    if let Some(value) = value {
        fields.push(("value", value.clone()));
    }
    object_from(fields)
}

fn changes(value: Value) -> Option<Vec<Change>> {
    let List(values) = value else {
        return None;
    };
    values
        .into_iter()
        .map(|value| {
            let Value::Object(mut fields) = value else {
                return None;
            };
            let block = into_text(take_field(&mut fields, "block")?)?;
            let payload = take_field(&mut fields, "value");
            match [
                take_field(&mut fields, "counter"),
                take_field(&mut fields, "id"),
                take_field(&mut fields, "singleton"),
                take_field(&mut fields, "order"),
            ] {
                [Some(last), None, None, None] if payload.is_none() => Some(Change::Counter {
                    block,
                    last: unsigned(&last)?,
                }),
                [None, Some(id), None, None] => Some(Change::Row {
                    block,
                    id: into_text(id)?,
                    value: payload,
                }),
                [None, None, Some(Bool(true)), None] => Some(Change::Singleton {
                    block,
                    value: payload,
                }),
                [None, None, None, Some(List(members))] if payload.is_none() => {
                    Some(Change::Order {
                        block,
                        members: members.into_iter().map(into_text).collect::<Option<_>>()?,
                    })
                }
                _ => None,
            }
        })
        .collect()
}

fn take_field(fields: &mut Vec<(String, Value)>, key: &str) -> Option<Value> {
    let index = fields.iter().position(|(name, _)| name == key)?;
    Some(fields.swap_remove(index).1)
}

fn into_text(value: Value) -> Option<String> {
    match value {
        Text(text) => Some(text),
        _ => None,
    }
}

pub(crate) fn number(value: u64) -> Value {
    if i128::from(value) <= MAX_SAFE_INTEGER {
        Integer(value.into())
    } else {
        Text(value.to_string())
    }
}

fn unsigned(value: &Value) -> Option<u64> {
    match value {
        Integer(value) => (*value).try_into().ok(),
        Text(value) => {
            let integer: u64 = value.parse().ok()?;
            (i128::from(integer) > MAX_SAFE_INTEGER && integer.to_string() == *value)
                .then_some(integer)
        }
        _ => None,
    }
}

fn text(value: &Value) -> Option<&str> {
    match value {
        Text(text) => Some(text),
        _ => None,
    }
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.field(key).ok().flatten()
}

fn list<T>(items: &[T], encode: impl Fn(&T) -> Value) -> Value {
    List(items.iter().map(encode).collect())
}

fn read_list<T>(value: &Value, decode: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.as_list().ok()?.iter().map(decode).collect()
}

fn strings(value: &Value) -> Option<Vec<String>> {
    read_list(value, |item| Some(text(item)?.into()))
}
