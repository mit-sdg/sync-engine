use std::collections::BTreeMap;

use engine::{
    persistence::{Change, ChangeSet},
    wire::Value,
};

type Position = (u64, usize);
type Rows = BTreeMap<String, BTreeMap<String, (Position, Option<Value>)>>;

/// Holds the changes after the replay base without retaining overwritten rows.
#[derive(Default)]
pub(super) struct StartupLog {
    rows: Rows,
    other: Vec<(Position, Change)>,
    last: Option<ChangeSet>,
}

impl StartupLog {
    pub(super) fn push(&mut self, sequence: u64, mut commit: ChangeSet) {
        for (index, change) in commit.changes.drain(..).enumerate() {
            let position = (sequence, index);
            match change {
                Change::Row { block, id, value } => {
                    self.rows
                        .entry(block)
                        .or_default()
                        .insert(id, (position, value));
                }
                change => self.other.push((position, change)),
            }
        }
        self.last = Some(commit);
    }

    pub(super) fn finish(mut self) -> Vec<ChangeSet> {
        let Some(mut last) = self.last else {
            return Vec::new();
        };
        // Keep tombstones and the order of surviving writes, including writes
        // spelled with different aliases of the same identity.
        for (block, rows) in self.rows {
            self.other
                .extend(rows.into_iter().map(|(id, (position, value))| {
                    (
                        position,
                        Change::Row {
                            block: block.clone(),
                            id,
                            value,
                        },
                    )
                }));
        }
        self.other.sort_unstable_by_key(|(position, _)| *position);
        last.changes = self.other.into_iter().map(|(_, change)| change).collect();
        vec![last]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::TraceId;

    #[test]
    fn compacts_rows_in_order_and_retains_removals() {
        let row = |id: &str, value| Change::Row {
            block: "Blog.Posts".into(),
            id: id.into(),
            value,
        };
        let first = row("OldBlog.Posts~1", Some(Value::Integer(1)));
        let second = row("Blog.Posts~1", Some(Value::Integer(2)));
        let removal = row("OldBlog.Posts~1", None);
        let counter = Change::Counter {
            block: "Blog.Posts".into(),
            last: 1,
        };
        let mut log = StartupLog::default();
        log.push(
            1,
            ChangeSet {
                request: "create".into(),
                now: 10,
                trace: TraceId(1),
                changes: vec![counter.clone(), first, second.clone()],
            },
        );
        log.push(
            2,
            ChangeSet {
                request: "remove".into(),
                now: 20,
                trace: TraceId(2),
                changes: vec![removal.clone()],
            },
        );
        assert_eq!(
            log.finish(),
            [ChangeSet {
                request: "remove".into(),
                now: 20,
                trace: TraceId(2),
                changes: vec![counter, second, removal],
            }]
        );
    }
}
