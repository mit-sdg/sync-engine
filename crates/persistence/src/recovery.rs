use std::path::{Path, PathBuf};

use engine::{
    TraceId,
    persistence::{ChangeSet, JournalError, JournalLocation, Replay, SchemaDescription, Snapshot},
};

use crate::{
    codec::{self, Header, Kind, StoreId},
    files::{self, Catalog, Entry},
    frame::{self, Frame},
};

pub(crate) struct Checkpoint {
    pub at: JournalLocation,
    pub snapshot: Snapshot,
    pub trace: TraceId,
    pub schema: SchemaDescription,
}

pub(crate) struct Record {
    pub sequence: u64,
    pub commit: ChangeSet,
    pub checkpoint: Option<Checkpoint>,
}

#[derive(Default)]
pub(crate) struct History {
    pub id: Option<StoreId>,
    pub records: Vec<Record>,
    pub snapshots: Vec<Checkpoint>,
    pub genesis: Option<(JournalLocation, SchemaDescription)>,
    pub active: Option<PathBuf>,
    pub last: u64,
    pub tail: Option<JournalError>,
    pub damaged_snapshots: Vec<JournalError>,
}

impl History {
    pub fn replay(mut self, until: u64) -> Option<Replay> {
        let mut base = self
            .snapshots
            .into_iter()
            .filter(|checkpoint| checkpoint.at.sequence <= until)
            .max_by_key(|checkpoint| checkpoint.at.sequence);
        for record in &mut self.records {
            if record.sequence <= until
                && let Some(checkpoint) = record.checkpoint.take()
                && base
                    .as_ref()
                    .is_none_or(|base| base.at.sequence < checkpoint.at.sequence)
            {
                base = Some(checkpoint);
            }
        }
        let (mut source, schema, snapshot, trace, start) = match base {
            Some(base) => {
                let sequence = base.at.sequence;
                (
                    base.at,
                    base.schema,
                    Some(base.snapshot),
                    base.trace,
                    sequence,
                )
            }
            None => {
                let (at, schema) = self.genesis?;
                (at, schema, None, TraceId(0), 0)
            }
        };
        source.offset = 0;
        let changes: Vec<_> = self
            .records
            .into_iter()
            .filter(|record| record.sequence > start && record.sequence <= until)
            .map(|record| record.commit)
            .collect();
        if snapshot.is_none() && changes.is_empty() {
            return None;
        }
        Some(Replay {
            schema,
            snapshot,
            last_trace: changes.last().map_or(trace, |commit| commit.trace),
            changes,
            source: Some(source),
        })
    }

    fn identify(&mut self, id: StoreId, at: JournalLocation) -> Result<(), JournalError> {
        if self.id.is_some_and(|known| known != id) {
            return Err(JournalError::OtherStore { at });
        }
        self.id = Some(id);
        Ok(())
    }
}

pub(crate) fn scan(directory: &Path, catalog: &Catalog) -> Result<History, JournalError> {
    let mut history = History::default();
    let mut oldest_log = catalog.logs.first().map(Entry::read).transpose()?;
    if let Some((file, bytes)) = catalog.logs.first().zip(oldest_log.as_deref()) {
        let header = frame::read(bytes).map_err(|detail| file.corrupt(0, file.sequence, detail))?;
        read_header(&mut history, file, Kind::Log, &header)?;
    }
    for file in &catalog.snapshots {
        let bytes = file.read()?;
        let header = match frame::read(&bytes) {
            Ok(header) => header,
            Err(detail) => {
                history
                    .damaged_snapshots
                    .push(file.corrupt(0, file.sequence, detail));
                continue;
            }
        };
        let schema = read_header(&mut history, file, Kind::Snapshot, &header)?;
        let at = file.at(header.size, file.sequence);
        let data = match frame::read(&bytes[header.size..]) {
            Ok(data) => data,
            Err(detail) => {
                history
                    .damaged_snapshots
                    .push(JournalError::Corrupt { at, detail });
                continue;
            }
        };
        if data.sequence != file.sequence || data.size != bytes.len() - header.size {
            return Err(file.corrupt(
                header.size,
                file.sequence,
                "invalid snapshot frame or trailing data",
            ));
        }
        let (snapshot, trace) = codec::decode(data.payload)
            .and_then(|value| codec::snapshot(&value))
            .ok_or_else(|| file.corrupt(header.size, file.sequence, "invalid snapshot payload"))?;
        history.snapshots.push(Checkpoint {
            at,
            schema,
            snapshot,
            trace,
        });
    }

    let floor = catalog.snapshots.first().map_or(0, |file| file.sequence);
    let mut previous = None;
    for (index, file) in catalog.logs.iter().enumerate() {
        let expected = previous.as_ref().map_or(1, |(next, _)| *next);
        if file.sequence < expected {
            return Err(file.corrupt(0, file.sequence, "overlapping log segment"));
        }
        if file.sequence > expected && (index != 0 || file.sequence > floor.saturating_add(1)) {
            return Err(JournalError::Corrupt {
                at: JournalLocation {
                    file: files::path(directory, Kind::Log, expected),
                    offset: 0,
                    sequence: expected,
                },
                detail: "missing log segment",
            });
        }
        let bytes = match oldest_log.take() {
            Some(bytes) => bytes,
            None => file.read()?,
        };
        let last = index + 1 == catalog.logs.len();
        previous = Some(read_log(&mut history, file, &bytes, last, previous)?);
    }
    for file in &catalog.snapshots {
        let next = file
            .sequence
            .checked_add(1)
            .ok_or_else(|| file.corrupt(0, file.sequence, "snapshot has no successor sequence"))?;
        if catalog
            .logs
            .binary_search_by_key(&next, |log| log.sequence)
            .is_err()
        {
            return Err(JournalError::Corrupt {
                at: JournalLocation {
                    file: files::path(directory, Kind::Log, next),
                    offset: 0,
                    sequence: next,
                },
                detail: "missing log segment after snapshot",
            });
        }
    }
    if let Some(first) = catalog.logs.first()
        && history.genesis.is_none()
        && history.snapshots.is_empty()
        && !history
            .records
            .iter()
            .any(|record| record.checkpoint.is_some())
    {
        return Err(first.corrupt(0, 1, "missing usable snapshot or store creation"));
    }
    Ok(history)
}

fn read_header(
    history: &mut History,
    file: &Entry,
    kind: Kind,
    frame: &Frame<'_>,
) -> Result<SchemaDescription, JournalError> {
    if frame.sequence != file.sequence {
        return Err(file.corrupt(0, file.sequence, "header sequence differs from file name"));
    }
    let value = codec::decode(frame.payload)
        .ok_or_else(|| file.corrupt(0, file.sequence, "invalid header JSON"))?;
    let Header { id, schema } =
        codec::header(&value, kind).map_err(|detail| file.corrupt(0, file.sequence, detail))?;
    history.identify(id, file.at(0, file.sequence))?;
    Ok(schema)
}

fn read_log(
    history: &mut History,
    file: &Entry,
    bytes: &[u8],
    last: bool,
    previous: Option<(u64, SchemaDescription)>,
) -> Result<(u64, SchemaDescription), JournalError> {
    let header = frame::read(bytes).map_err(|detail| file.corrupt(0, file.sequence, detail))?;
    let schema = read_header(history, file, Kind::Log, &header)?;
    let mut offset = header.size;
    let mut sequence = file.sequence;
    let preceding_schema = previous
        .as_ref()
        .filter(|(next, _)| *next == sequence)
        .map(|(_, schema)| schema)
        .or_else(|| {
            history
                .snapshots
                .iter()
                .find(|snapshot| snapshot.at.sequence.checked_add(1) == Some(sequence))
                .map(|snapshot| &snapshot.schema)
        });
    let changed = preceding_schema.is_some_and(|previous| previous != &schema);
    let start = history.records.len();
    while offset < bytes.len() {
        let frame = match frame::read(&bytes[offset..]) {
            Ok(frame) => frame,
            Err(detail) if last && (offset != header.size || (!changed && sequence != 1)) => {
                if has_later_record(&bytes[offset..]) {
                    return Err(file.corrupt(offset, sequence, detail));
                }
                history.tail = Some(file.corrupt(offset, sequence, detail));
                break;
            }
            Err(detail) => return Err(file.corrupt(offset, sequence, detail)),
        };
        if frame.sequence != sequence {
            return Err(file.corrupt(offset, sequence, "unexpected record sequence"));
        }
        let (commit, checkpoint) = codec::decode(frame.payload)
            .and_then(|value| codec::commit(&value))
            .ok_or_else(|| file.corrupt(offset, sequence, "invalid change set payload"))?;
        let first = offset == header.size;
        if (first && changed && checkpoint.is_none())
            || (checkpoint.is_some()
                && (!first || sequence == 1 || preceding_schema == Some(&schema)))
        {
            return Err(file.corrupt(
                offset,
                sequence,
                "schema transition requires a checkpoint at the start of a new segment",
            ));
        }
        let checkpoint = checkpoint.map(|snapshot| Checkpoint {
            at: file.at(offset, sequence),
            snapshot,
            trace: commit.trace,
            schema: schema.clone(),
        });
        if let Some(snapshot) = history
            .snapshots
            .iter()
            .find(|snapshot| snapshot.at.sequence == sequence)
            && (snapshot.schema != schema || snapshot.trace != commit.trace)
        {
            return Err(file.corrupt(
                offset,
                sequence,
                "record disagrees with snapshot schema or trace",
            ));
        }
        history.records.push(Record {
            sequence,
            commit,
            checkpoint,
        });
        offset += frame.size;
        sequence = sequence
            .checked_add(1)
            .ok_or_else(|| file.corrupt(offset, sequence, "record sequence exhausted"))?;
    }
    if start == history.records.len() && (changed || file.sequence == 1 || !last) {
        return Err(file.corrupt(offset, sequence, "missing first record in log segment"));
    }
    if file.sequence == 1 {
        history.genesis = Some((file.at(0, 1), schema.clone()));
    }
    history.active = Some(file.path.clone());
    history.last = sequence - 1;
    Ok((sequence, schema))
}

fn has_later_record(bytes: &[u8]) -> bool {
    // A damaged length can hide a following frame, so also search the suffix.
    (1..bytes.len().saturating_sub(frame::PREFIX)).any(|offset| {
        bytes[offset + frame::PREFIX..].starts_with(br#"{"request":"#)
            && frame::read(&bytes[offset..]).is_ok_and(|frame| {
                codec::decode(frame.payload)
                    .and_then(|value| codec::commit(&value))
                    .is_some()
            })
    })
}
