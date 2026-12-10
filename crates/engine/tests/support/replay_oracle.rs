use std::collections::BTreeMap;

use engine::{
    TraceId,
    persistence::{BlockKind, Change, LoadedState, SchemaDescription, Snapshot},
    wire::Value,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boundary {
    pub store: [u8; 16],
    pub sequence: u64,
    pub trace: TraceId,
    pub now: u64,
    pub schema: SchemaDescription,
}

impl Boundary {
    pub fn loaded(store: [u8; 16], loaded: &LoadedState) -> Self {
        Self {
            store,
            sequence: loaded.last_sequence,
            trace: loaded.last_trace,
            now: loaded.committed_now,
            schema: loaded.state.schema.clone(),
        }
    }
}

pub fn stored_snapshot(loaded: &LoadedState) -> Snapshot {
    let mut state = Vec::new();
    for (block, saved) in &loaded.state.blocks {
        if let Some(last) = saved.counter {
            state.push(Change::Counter {
                block: block.clone(),
                last,
            });
        }
        if let Some(value) = &saved.singleton {
            state.push(Change::Singleton {
                block: block.clone(),
                value: value.clone(),
            });
        }
        for (id, value) in &saved.rows {
            state.push(Change::Row {
                block: block.clone(),
                id: id.clone(),
                value: Some(value.clone()),
            });
        }
        if let Some(members) = &saved.order {
            state.push(Change::Order {
                block: block.clone(),
                members: members.clone(),
            });
        }
    }
    Snapshot { state }
}

pub fn assert_matches(boundary: &Boundary, live: &Snapshot, actual: &Snapshot, source: &str) {
    if let Some(difference) = difference(live, actual, &boundary.schema) {
        panic!(
            "{source} at sequence {} differs in {difference}",
            boundary.sequence
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Target<'a> {
    Counter,
    Singleton,
    Row(&'a str),
    Order,
}

fn entries(snapshot: &Snapshot) -> BTreeMap<(&str, Target<'_>), &Change> {
    let mut entries = BTreeMap::new();
    for change in &snapshot.state {
        let (block, target) = match change {
            Change::Counter { block, .. } => (block, Target::Counter),
            Change::Singleton { block, .. } => (block, Target::Singleton),
            Change::Row { block, id, .. } => (block, Target::Row(id)),
            Change::Order { block, .. } => (block, Target::Order),
            Change::OrderEdits { .. } => panic!("expected a complete snapshot"),
        };
        assert!(
            entries.insert((block.as_str(), target), change).is_none(),
            "duplicate snapshot entry in {block}"
        );
    }
    entries
}

pub fn difference(
    live: &Snapshot,
    actual: &Snapshot,
    schema: &SchemaDescription,
) -> Option<String> {
    let live = entries(live);
    let actual = entries(actual);
    let mut keys = live
        .keys()
        .chain(actual.keys())
        .copied()
        .collect::<Vec<_>>();
    keys.sort_unstable();
    keys.dedup();
    for key @ (block, target) in keys {
        let (left, right) = (live.get(&key).copied(), actual.get(&key).copied());
        if left == right {
            continue;
        }
        return Some(match target {
            Target::Counter => {
                let counter = [left, right]
                    .into_iter()
                    .flatten()
                    .find_map(|change| match change {
                        Change::Counter { last, .. } => Some(last),
                        _ => None,
                    })
                    .unwrap();
                format!("{block} identity {block}~{counter} (identity counter)")
            }
            Target::Row(id) => format!("{block} identity {id} (row or membership)"),
            Target::Singleton
                if schema.blocks.iter().any(|declaration| {
                    declaration.name == block
                        && matches!(declaration.kind, BlockKind::SingletonSubset { .. })
                }) =>
            {
                let identity = [left, right]
                    .into_iter()
                    .flatten()
                    .find_map(|change| match change {
                        Change::Singleton {
                            value: Some(Value::List(parts)),
                            ..
                        } => match parts.as_slice() {
                            [Value::String(id), _] => Some(id.as_str()),
                            _ => None,
                        },
                        _ => None,
                    })
                    .unwrap_or("<singleton>");
                format!("{block} identity {identity} (singleton)")
            }
            Target::Singleton => format!("{block} identity <singleton> (singleton)"),
            Target::Order => {
                let (left, right) = (members(left), members(right));
                let index = left.iter().zip(right).take_while(|(a, b)| a == b).count();
                let id = left
                    .get(index)
                    .or_else(|| right.get(index))
                    .map_or("<empty>", String::as_str);
                format!("{block} identity {id} (sequence position {index})")
            }
        });
    }
    None
}

fn members(change: Option<&Change>) -> &[String] {
    match change {
        Some(Change::Order { members, .. }) => members,
        _ => &[],
    }
}
