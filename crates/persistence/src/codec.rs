mod schema;

use engine::{
    TraceId,
    persistence::{Change, ChangeSet, JournalError, OrderEdit, SchemaDescription, Snapshot},
    wire::{Value, json, object_from},
};

use Value::{Bool, Integer, List, String as Text};

const VERSION: i128 = 5;
pub(crate) const RECREATE_V3: &str =
    "journal format v3 is incompatible; recreate the store in format v5";
pub(crate) const RECREATE_V4: &str =
    "journal format v4 is incompatible; recreate the store in format v5";

pub(crate) fn is_v3_header(value: &Value) -> bool {
    field(value, "version") == Some(&Integer(3))
}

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
        ("version", Integer(VERSION)),
        ("kind", Text(kind.into())),
        (
            "store",
            Text(id.iter().map(|byte| format!("{byte:02x}")).collect()),
        ),
        ("schema", schema::encode(schema)),
    ])
}

pub(crate) fn header(value: &Value, kind: Kind) -> Result<Header, &'static str> {
    match field(value, "version") {
        Some(Integer(VERSION)) => {}
        Some(Integer(4)) => return Err(RECREATE_V4),
        _ => return Err("unsupported journal format version"),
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
    json::encode_exact(value).ok_or(JournalError::Encoding)
}

pub(crate) fn decode(bytes: &[u8]) -> Option<Value> {
    json::decode_exact(bytes, bytes.len())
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
            state: changes(data, Layout::Snapshot)?,
        }),
        None => None,
    };
    Some((
        ChangeSet {
            request: into_text(take_field(&mut fields, "request")?)?,
            now: unsigned(&take_field(&mut fields, "time")?)?,
            trace: TraceId(unsigned(&take_field(&mut fields, "trace")?)?),
            changes: changes(take_field(&mut fields, "changes")?, Layout::Commit)?,
        },
        checkpoint,
    ))
}

pub(crate) fn snapshot_value(snapshot: &Snapshot, trace: TraceId, now: u64) -> Value {
    object_from([
        ("trace", number(trace.0)),
        ("state", changes_value(&snapshot.state)),
        ("time", number(now)),
    ])
}

pub(crate) fn snapshot(value: Value) -> Option<(Snapshot, TraceId, u64)> {
    let Value::Object(mut fields) = value else {
        return None;
    };
    Some((
        Snapshot {
            state: changes(take_field(&mut fields, "state")?, Layout::Snapshot)?,
        },
        TraceId(unsigned(&take_field(&mut fields, "trace")?)?),
        match take_field(&mut fields, "time") {
            Some(time) => unsigned(&time)?,
            None => 0,
        },
    ))
}

pub(crate) fn changes_value(changes: &[Change]) -> Value {
    list(changes, |change| match change {
        Change::Counter { block, last } => {
            object_from([("block", Text(block.clone())), ("counter", number(*last))])
        }
        Change::Row { block, id, value } => entry(block, ("id", Text(id.clone())), value),
        Change::Singleton { block, value } => entry(block, ("singleton", Bool(true)), value),
        Change::OrderEdits { block, edits } => object_from([
            ("block", Text(block.clone())),
            ("edits", list(edits, order_edit_value)),
        ]),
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

fn order_edit_value(edit: &OrderEdit) -> Value {
    let mut fields = vec![("id", Text(edit.id.clone()))];
    if let Some(from) = edit.from {
        fields.push(("from", Integer(from as i128)));
    }
    if let Some(to) = edit.to {
        fields.push(("to", Integer(to as i128)));
    }
    object_from(fields)
}

fn order_edit(value: Value) -> Option<OrderEdit> {
    let Value::Object(mut fields) = value else {
        return None;
    };
    let id = into_text(take_field(&mut fields, "id")?)?;
    let mut index = |key| match take_field(&mut fields, key) {
        Some(Integer(value)) => Some(Some(usize::try_from(value).ok()?)),
        Some(_) => None,
        None => Some(None),
    };
    let from = index("from")?;
    let to = index("to")?;
    (fields.is_empty() && (from.is_some() || to.is_some())).then_some(OrderEdit { id, from, to })
}

#[derive(Clone, Copy)]
enum Layout {
    Snapshot,
    Commit,
}

fn changes(value: Value, layout: Layout) -> Option<Vec<Change>> {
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
                take_field(&mut fields, "edits"),
            ] {
                [Some(last), None, None, None, None] if payload.is_none() => {
                    Some(Change::Counter {
                        block,
                        last: unsigned(&last)?,
                    })
                }
                [None, Some(id), None, None, None] => Some(Change::Row {
                    block,
                    id: into_text(id)?,
                    value: payload,
                }),
                [None, None, Some(Bool(true)), None, None] => Some(Change::Singleton {
                    block,
                    value: payload,
                }),
                [None, None, None, Some(List(members)), None]
                    if payload.is_none() && matches!(layout, Layout::Snapshot) =>
                {
                    Some(Change::Order {
                        block,
                        members: members.into_iter().map(into_text).collect::<Option<_>>()?,
                    })
                }
                [None, None, None, None, Some(List(edits))]
                    if payload.is_none() && matches!(layout, Layout::Commit) =>
                {
                    Some(Change::OrderEdits {
                        block,
                        edits: edits.into_iter().map(order_edit).collect::<Option<_>>()?,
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
    Integer(value.into())
}

fn unsigned(value: &Value) -> Option<u64> {
    let Integer(value) = value else {
        return None;
    };
    (*value).try_into().ok()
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
