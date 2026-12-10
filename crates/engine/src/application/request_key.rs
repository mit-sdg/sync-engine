use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use crate::{
    Code, Failure, Fault, Flow, Key, KeyPart, Ref, Relations, RequestEnd, Single, Store, Table,
    TableOrder, TableSource,
    persistence::{Block, BlockKind, Collection, Row, SchemaDescription},
    wire::{BadInput, Shape, Value, Wire, WireCx, json, object},
};

const RECORDS: &str = "$requesting.records";
const CUTOFF: &str = "$requesting.prunedThrough";
const RECORD: Key = Key::new(RECORDS);
const HASH: Key = Key::within("key hash", RECORDS);
const PRUNED: Key = Key::new(CUTOFF);
const ANSWER_LIMIT: usize = 64 * 1024;

pub const INVALID: Code = "RequestKeyInvalid";
pub const EXPIRED: Code = "RequestKeyExpired";
pub const REUSED: Code = "RequestKeyReused";

/// Validated request key metadata.
pub struct RequestKey {
    hash: String,
    fingerprint: Sha256,
    issued: u64,
    oldest: Option<u64>,
    session_field: Option<&'static str>,
    missing_session: bool,
}

impl RequestKey {
    pub fn parse(
        key: &str,
        now: u64,
        retention: u64,
        session_field: Option<&'static str>,
        missing_session: bool,
    ) -> Result<Self, Code> {
        let (issued, nonce) = key.split_once('.').ok_or(INVALID)?;
        let issued = issued
            .parse::<u64>()
            .ok()
            .filter(|time| time.to_string() == issued && *time <= now.saturating_add(300_000))
            .ok_or(INVALID)?;
        if !(32..=128).contains(&nonce.len())
            || nonce.len() % 2 != 0
            || !nonce.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(INVALID);
        }
        let oldest = now.checked_sub(retention);
        if oldest.is_some_and(|oldest| issued < oldest) {
            return Err(EXPIRED);
        }
        let mut fingerprint = Sha256::new();
        // Bind the fingerprint to the secret key so the journal alone cannot verify input guesses.
        fingerprint.update(b"Requesting fingerprint\0");
        fingerprint.update(key.as_bytes());
        fingerprint.update([0]);
        Ok(Self {
            hash: hex(&Sha256::digest(key.as_bytes())),
            fingerprint,
            issued,
            oldest,
            session_field,
            missing_session,
        })
    }

    pub fn fingerprint(
        &self,
        address: &str,
        mut input: Value,
        shape: &Shape,
    ) -> Result<String, Code> {
        if let Value::Object(fields) = &mut input {
            fields.retain(|(name, _)| self.session_field != Some(name.as_str()));
        }
        canonicalize(&mut input, shape);
        let input = json::encode_exact(&input).ok_or("BadInput")?;
        let mut hash = self.fingerprint.clone();
        hash.update(address.as_bytes());
        hash.update([0]);
        hash.update(input);
        Ok(hex(&hash.finalize()))
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn canonicalize(value: &mut Value, shape: &Shape) {
    match (value, shape) {
        (value, Shape::Optional(inner) | Shape::Nullable(inner) | Shape::Credential(inner)) => {
            canonicalize(value, inner);
        }
        (Value::Object(fields), shape) => {
            let row = match shape {
                Shape::Row(row) => row.as_slice(),
                Shape::OneOf(shapes) => shapes
                    .iter()
                    .find_map(|shape| match shape {
                        Shape::Row(row) if row.iter().any(|(name, shape)| {
                            matches!(shape, Shape::Classification(names) if fields.iter().any(
                                |(key, value)| key == name && matches!(value, Value::String(tag) if names.contains(&tag.as_str()))
                            ))
                        }) => Some(row.as_slice()),
                        _ => None,
                    })
                    .unwrap_or_default(),
                _ => &[],
            };
            for (name, value) in fields.iter_mut() {
                let shape = row
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, shape)| shape);
                canonicalize(value, shape.unwrap_or(&Shape::Any));
            }
            fields.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
        }
        (Value::List(items), shape) => {
            for (index, item) in items.iter_mut().enumerate() {
                let shape = match shape {
                    Shape::List(inner) | Shape::Set(inner) => inner.as_ref(),
                    Shape::Tuple(shapes) => shapes.get(index).unwrap_or(&Shape::Any),
                    _ => &Shape::Any,
                };
                canonicalize(item, shape);
            }
            if matches!(shape, Shape::Set(_)) {
                items.sort_by_cached_key(json::encode_exact);
            }
        }
        _ => {}
    }
}

/// The result of a keyed flow or its saved outcome.
pub enum KeyedEnd {
    Fresh(Result<RequestEnd<Value, Code>, Failure<Code>>),
    Replayed(RequestEnd<String, String>),
}

crate::wire_fields! {
    #[derive(Clone, PartialEq, Eq)]
    struct Record {
        hash: String => required("hash"),
        fingerprint: String => required("fingerprint"),
        outcome: RequestEnd<String, String> => required("outcome"),
        issued: u64 => required("issued"),
        made: u64 => required("made"),
    }
}

impl Wire for RequestEnd<String, String> {
    fn shape() -> Shape {
        Shape::Any
    }

    fn encode(&self, _: &WireCx) -> Value {
        let (kind, text) = match self {
            Self::Answer(answer) => ("answer", answer),
            Self::CommitError(code) => ("error", code),
        };
        object(vec![(kind, Value::String(text.clone()))])
    }

    fn decode(value: &Value, _: &WireCx) -> Result<Self, BadInput> {
        match value.as_object()? {
            [(kind, Value::String(text))] if text.len() <= ANSWER_LIMIT => match kind.as_str() {
                "answer" if json::decode(text.as_bytes(), ANSWER_LIMIT).is_some() => {
                    return Ok(Self::Answer(text.clone()));
                }
                "error" => return Ok(Self::CommitError(text.clone())),
                _ => {}
            },
            _ => {}
        }
        Err(BadInput::Expected("recorded request outcome"))
    }
}

/// Durable request outcomes and their expiration order.
pub struct Requesting {
    records: Table<Record>,
    pruned: Single<u64>,
    issued: BTreeSet<(u64, Ref)>,
}

impl Requesting {
    pub fn new(store: &mut Store, wire: &mut WireCx) -> Result<Self, Fault> {
        let relations = Relations::new(store, &[RECORD, HASH, PRUNED]);
        let records = Table::new(
            store,
            relations,
            RECORD,
            TableOrder::Set,
            TableSource::Owned,
            |row: &Record, _, _, facts| facts.unique(HASH, &row.hash),
        )?;
        let origin = records.origin().ok_or_else(|| Fault::execution(RECORDS))?;
        wire.register_origin(RECORDS, origin)
            .map_err(|_| Fault::execution(RECORDS))?;
        records.persist(store, RECORDS);
        let pruned = Single::new(store, relations, PRUNED, |_, _| {});
        pruned.persist(store, CUTOFF);
        Ok(Self {
            records,
            pruned,
            issued: BTreeSet::new(),
        })
    }

    pub fn restore_index(&mut self, store: &Store) -> Result<(), Fault> {
        self.issued = store
            .read(0, |flow| {
                let rows = self.records.read(flow);
                Ok(rows
                    .iter()
                    .filter_map(|id| rows.get(id).map(|row| (row.issued, id)))
                    .collect())
            })
            .map_err(|Failure::Fault(fault): Failure<std::convert::Infallible>| fault)?;
        Ok(())
    }

    pub fn describe(schema: &mut SchemaDescription) {
        for (name, kind) in [
            (RECORDS, BlockKind::Owned(Collection::Set)),
            (CUTOFF, BlockKind::Singleton { required: false }),
        ] {
            schema.blocks.push(Block {
                name: name.into(),
                kind,
                row: Row::default(),
            });
        }
    }

    pub fn run(
        &mut self,
        store: &mut Store,
        name: &str,
        (now, seed): (u64, u64),
        key: RequestKey,
        fingerprint: String,
        run: impl FnOnce(&mut Flow<'static>) -> Result<RequestEnd<Value, Code>, Code>,
    ) -> KeyedEnd {
        let existing = store.read(now, |flow| {
            let rows = self.records.read(flow);
            let record = rows
                .find_parts(HASH, vec![KeyPart::new(&key.hash)])
                .and_then(|id| rows.get(id));
            match record {
                Some(record) if record.fingerprint == fingerprint => {
                    Ok(Some(record.outcome.clone()))
                }
                Some(_) => Err(REUSED),
                None if self
                    .pruned
                    .get(flow)
                    .is_some_and(|cutoff| key.issued <= *cutoff) =>
                {
                    Err(EXPIRED)
                }
                None if key.missing_session => Err("Unauthorized"),
                None => Ok(None),
            }
        });
        match existing {
            Ok(Some(outcome)) => return KeyedEnd::Replayed(outcome),
            Err(error) => return KeyedEnd::Fresh(Err(error)),
            Ok(None) => {}
        }
        let expired: Vec<_> = self
            .issued
            .iter()
            .copied()
            .take_while(|(issued, _)| key.oldest.is_some_and(|oldest| *issued < oldest))
            .take(2)
            .collect();
        let result = store.named_flow(name, now, seed, |flow| {
            let end = run(flow)?;
            let outcome = match &end {
                RequestEnd::Answer(value) => json::encode_limited(value, ANSWER_LIMIT)
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .map(RequestEnd::Answer),
                RequestEnd::CommitError(code) if code.len() <= ANSWER_LIMIT => {
                    Some(RequestEnd::CommitError((*code).into()))
                }
                RequestEnd::CommitError(_) => None,
            };
            let Some(outcome) = outcome else {
                flow.record_fault(Fault::execution(
                    "recorded request outcome exceeds its wire limits",
                ));
                return Err("InternalError");
            };
            let made = flow.now().0;
            let mut rows = self.records.tx(flow);
            for &(_, id) in &expired {
                rows.remove(id);
            }
            let id = rows.add(Record {
                hash: key.hash,
                fingerprint,
                outcome,
                issued: key.issued,
                made,
            });
            if let Some(&(cutoff, _)) = expired.last()
                && self
                    .pruned
                    .get(flow)
                    .is_none_or(|previous| cutoff > *previous)
            {
                self.pruned.tx(flow).set(cutoff);
            }
            Ok((end, id))
        });
        KeyedEnd::Fresh(result.map(|(end, id)| {
            for entry in expired {
                self.issued.remove(&entry);
            }
            self.issued.insert((key.issued, id));
            end
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_answer_rolls_back_the_flow_and_leaves_the_key_available() {
        let mut store = Store::new().unwrap();
        let mut wire = WireCx::default();
        let mut requesting = Requesting::new(&mut store, &mut wire).unwrap();
        const STATE: Key = Key::new("state");
        let relations = Relations::new(&mut store, &[STATE]);
        let state = Single::new(&mut store, relations, STATE, |_, _| {});
        let key = || {
            RequestKey::parse("1.00000000000000000000000000000001", 1, 100, None, false).unwrap()
        };
        let result = requesting.run(
            &mut store,
            "test",
            (1, 0),
            key(),
            "fingerprint".into(),
            |flow| {
                state.tx(flow).set(1u64);
                Ok(RequestEnd::Answer(Value::String("a".repeat(ANSWER_LIMIT))))
            },
        );
        assert!(matches!(result, KeyedEnd::Fresh(Err(Failure::Fault(_)))));
        assert_eq!(
            store
                .read(1, |flow| Ok::<_, ()>(state.get(flow).copied()))
                .unwrap(),
            None
        );
        let result = requesting.run(
            &mut store,
            "test",
            (1, 0),
            key(),
            "fingerprint".into(),
            |_| Ok(RequestEnd::Answer(Value::Null)),
        );
        assert!(matches!(
            result,
            KeyedEnd::Fresh(Ok(RequestEnd::Answer(Value::Null)))
        ));
    }
}
