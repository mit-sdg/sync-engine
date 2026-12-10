use engine::{
    TraceId,
    persistence::{Change, ChangeSet, JournalError, OrderEdit, SchemaDescription, Snapshot},
    wire::{Value, json, object_from},
};

use Value::{Bool, Integer, List, String as Text};

const VERSION: i128 = 6;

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
        ("schema", schema.to_wire()),
    ])
}

pub(crate) fn header(value: &Value, kind: Kind) -> Result<Header, &'static str> {
    if field(value, "version") != Some(&Integer(VERSION)) {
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
            schema: SchemaDescription::from_wire(field(value, "schema")?)?,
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
    ];
    fields.push(match checkpoint {
        Some(snapshot) => ("checkpoint", changes_value(&snapshot.state)),
        None => ("changes", changes_value(&commit.changes)),
    });
    object_from(fields)
}

pub(crate) fn commit(
    value: Value,
    schema: &SchemaDescription,
) -> Option<(ChangeSet, Option<Snapshot>)> {
    let Value::Object(mut fields) = value else {
        return None;
    };
    let (checkpoint, changes) = match (
        take_field(&mut fields, "checkpoint"),
        take_field(&mut fields, "changes"),
    ) {
        (Some(data), None) => (
            Some(Snapshot {
                state: changes(data, Layout::Snapshot)?,
            }),
            Vec::new(),
        ),
        (None, Some(data)) => (None, changes(data, Layout::Commit(schema))?),
        _ => return None,
    };
    Some((
        ChangeSet {
            request: into_text(take_field(&mut fields, "request")?)?,
            now: unsigned(&take_field(&mut fields, "time")?)?,
            trace: TraceId(unsigned(&take_field(&mut fields, "trace")?)?),
            changes,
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
    let operation = match edit {
        OrderEdit::Append { .. } => ("append", Bool(true)),
        OrderEdit::Move { before, .. } => (
            "before",
            before.as_ref().map_or(Value::Null, |id| Text(id.clone())),
        ),
        OrderEdit::Remove { .. } => ("remove", Bool(true)),
    };
    object_from([("id", Text(edit.id().clone())), operation])
}

fn order_edit(value: Value, origins: &[String]) -> Option<OrderEdit> {
    let Value::Object(mut fields) = value else {
        return None;
    };
    let id = order_identity(into_text(take_field(&mut fields, "id")?)?, origins)?;
    let [(operation, value)] = <[_; 1]>::try_from(fields).ok()?;
    match (operation.as_str(), value) {
        ("append", Bool(true)) => Some(OrderEdit::Append { id }),
        ("before", Text(before)) if before != id => Some(OrderEdit::Move {
            id,
            before: Some(order_identity(before, origins)?),
        }),
        ("before", Value::Null) => Some(OrderEdit::Move { id, before: None }),
        ("remove", Bool(true)) => Some(OrderEdit::Remove { id }),
        _ => None,
    }
}

fn order_identity(id: String, origins: &[String]) -> Option<String> {
    let (origin, number) = id.rsplit_once('~')?;
    if number.starts_with('0') || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    number.parse::<u64>().ok()?;
    origins
        .iter()
        .any(|allowed| allowed == origin)
        .then_some(id)
}

#[derive(Clone, Copy)]
enum Layout<'a> {
    Snapshot,
    Commit(&'a SchemaDescription),
}

fn changes(value: Value, layout: Layout<'_>) -> Option<Vec<Change>> {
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
                [None, None, None, None, Some(List(edits))] if payload.is_none() => {
                    let Layout::Commit(schema) = layout else {
                        return None;
                    };
                    let origins = schema.sequence_origins(&block)?;
                    let edits = edits
                        .into_iter()
                        .map(|edit| order_edit(edit, origins))
                        .collect::<Option<_>>()?;
                    Some(Change::OrderEdits { block, edits })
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
