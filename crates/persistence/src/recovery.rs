use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
};

use engine::{
    TraceId,
    persistence::{
        Change, JournalError, JournalLocation, LoadError, LoadedState, LogGrowth,
        SchemaDescription, Snapshot, StateBuilder,
    },
};

use crate::{
    codec::{self, Header, Kind, StoreId},
    files::{self, Catalog, Entry},
    frame::{ReadFrame, Reader},
};

#[derive(Clone, Copy)]
pub(crate) struct Boundary {
    pub sequence: u64,
    pub log_start: u64,
}

struct Checkpoint {
    at: JournalLocation,
    snapshot: Snapshot,
    trace: TraceId,
    now: u64,
    schema: SchemaDescription,
}

pub(crate) struct LogRecord {
    pub sequence: u64,
    pub request: String,
    pub now: u64,
    pub trace: TraceId,
    pub detail: Option<LogDetail>,
}

pub(crate) enum LogDetail {
    OrderEdits(Vec<Change>),
    Checkpoint(Snapshot),
}

#[derive(Clone, Copy)]
pub(crate) enum Scan {
    State { until: u64 },
    Closed { until: u64 },
    Inspect { until: u64 },
    Log,
}

impl Scan {
    fn until(self) -> u64 {
        match self {
            Self::State { until } | Self::Closed { until } | Self::Inspect { until } => until,
            Self::Log => u64::MAX,
        }
    }
}

#[derive(Default)]
pub(crate) struct History {
    pub id: Option<StoreId>,
    pub records: Vec<LogRecord>,
    state: Option<StateBuilder>,
    pub retained: Option<Boundary>,
    base: Option<(JournalLocation, SchemaDescription)>,
    pub active: Option<PathBuf>,
    pub active_start: u64,
    pub segment_growth: Option<LogGrowth>,
    pub last: u64,
    pub last_trace: Option<TraceId>,
    pub committed_now: u64,
    pub log_growth: Option<LogGrowth>,
    pub tail: Option<DamagedTail>,
    pub damaged_snapshots: Vec<JournalError>,
}

pub(crate) struct DamagedTail {
    pub at: JournalLocation,
    detail: &'static str,
    last: u64,
}

impl fmt::Display for DamagedTail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}; dropped sequences {} through {}",
            JournalError::Corrupt {
                at: self.at.clone(),
                detail: self.detail
            },
            self.at.sequence,
            self.last,
        )
    }
}

impl History {
    pub fn schema(&self) -> Option<&SchemaDescription> {
        self.base.as_ref().map(|(_, schema)| schema)
    }

    pub fn into_state(self) -> Result<Option<LoadedState>, LoadError> {
        let (Some((source, _)), Some(state), Some(last_trace)) =
            (self.base, self.state, self.last_trace)
        else {
            return Ok(None);
        };
        let state = state
            .finish()
            .map_err(|error| error.at(Some(source.clone())))?;
        Ok(Some(LoadedState {
            state,
            last_sequence: self.last,
            last_trace,
            committed_now: self.committed_now,
            source: Some(source),
        }))
    }

    fn begin(&mut self, at: JournalLocation, schema: SchemaDescription, scan: Scan) {
        if !matches!(scan, Scan::Log) {
            self.state = Some(StateBuilder::new(schema.clone()));
        }
        self.base = Some((at, schema));
    }

    fn apply(
        &mut self,
        apply: impl FnOnce(&mut StateBuilder) -> Result<(), LoadError>,
        at: impl FnOnce() -> JournalLocation,
    ) -> Result<(), LoadError> {
        if let Some(state) = &mut self.state {
            apply(state).map_err(|error| error.at(Some(at())))?;
        }
        Ok(())
    }

    fn identify(&mut self, id: StoreId, at: JournalLocation) -> Result<(), JournalError> {
        if self.id.is_some_and(|known| known != id) {
            return Err(JournalError::OtherStore { at });
        }
        self.id = Some(id);
        Ok(())
    }

    fn remember(
        &mut self,
        checkpoint: Checkpoint,
        log_start: u64,
        scan: Scan,
    ) -> Result<(), LoadError> {
        let sequence = checkpoint.at.sequence;
        if self
            .retained
            .is_none_or(|previous| previous.sequence < sequence)
        {
            self.retained = Some(Boundary {
                sequence,
                log_start,
            });
            let Checkpoint {
                at,
                schema,
                snapshot,
                trace,
                now,
            } = checkpoint;
            self.begin(at.clone(), schema, scan);
            self.last_trace = Some(trace);
            self.committed_now = self.committed_now.max(now);
            self.log_growth = None;
            self.apply(|state| state.apply_snapshot(snapshot.state), || at)?;
        }
        Ok(())
    }
}

pub(crate) fn scan(directory: &Path, catalog: &Catalog, scan: Scan) -> Result<History, LoadError> {
    let mut history = History::default();
    let until = scan.until();
    let mut snapshots = BTreeMap::new();
    let latest = matches!(scan, Scan::State { .. } | Scan::Closed { .. });
    for file in catalog
        .snapshots
        .iter()
        .rev()
        .filter(|file| file.sequence <= until)
    {
        let sequence = file.sequence;
        let next = sequence
            .checked_add(1)
            .ok_or_else(|| file.corrupt(0, sequence, "snapshot has no successor sequence"))?;
        if sequence < until
            && catalog
                .logs
                .binary_search_by_key(&next, |log| log.sequence)
                .is_err()
        {
            return Err(missing_log(directory, next, "missing log segment after snapshot").into());
        }
        let mut reader = Reader::open(file)?;
        let header = match reader.next(sequence)? {
            ReadFrame::Complete(frame)
                if frame.sequence == sequence && frame.synced_through == sequence =>
            {
                decode_header(&mut history, file, Kind::Snapshot, frame.payload)?
            }
            ReadFrame::Complete(_) => {
                return Err(file
                    .corrupt(0, sequence, "header sequence differs from file name")
                    .into());
            }
            ReadFrame::Damaged(detail) => {
                history
                    .damaged_snapshots
                    .push(file.corrupt(0, sequence, detail));
                continue;
            }
            ReadFrame::End => {
                history.damaged_snapshots.push(file.corrupt(
                    0,
                    sequence,
                    "missing snapshot header",
                ));
                continue;
            }
        };
        let offset = reader.offset;
        let data = match reader.next(sequence)? {
            ReadFrame::Complete(frame)
                if frame.sequence == sequence && frame.synced_through == sequence =>
            {
                frame.payload
            }
            ReadFrame::Complete(_) => {
                return Err(file
                    .corrupt(offset, sequence, "unexpected record sequence")
                    .into());
            }
            ReadFrame::Damaged(detail) => {
                history
                    .damaged_snapshots
                    .push(file.corrupt(offset, sequence, detail));
                continue;
            }
            ReadFrame::End => {
                history.damaged_snapshots.push(file.corrupt(
                    offset,
                    sequence,
                    "missing snapshot frame",
                ));
                continue;
            }
        };
        let (snapshot, trace, now) = codec::decode(data)
            .and_then(codec::snapshot)
            .ok_or_else(|| file.corrupt(offset, sequence, "invalid snapshot payload"))?;
        if reader.has_more() {
            return Err(file
                .corrupt(offset, sequence, "trailing data after snapshot frame")
                .into());
        }
        snapshots.insert(sequence, (header.clone(), trace));
        history.remember(
            Checkpoint {
                at: file.at(offset, sequence),
                snapshot,
                trace,
                now,
                schema: header,
            },
            next,
            scan,
        )?;
        if latest {
            break;
        }
    }

    let start = if latest {
        history.retained.map_or(1, |boundary| boundary.log_start)
    } else {
        1
    };
    let mut previous = None;
    for (index, file) in catalog
        .logs
        .iter()
        .enumerate()
        .take_while(|(_, file)| file.sequence <= until)
        .filter(|(_, file)| file.sequence >= start)
    {
        if let Some((expected, _)) = &previous {
            if file.sequence < *expected {
                return Err(file
                    .corrupt(0, file.sequence, "overlapping log segment")
                    .into());
            }
            if file.sequence > *expected {
                return Err(missing_log(directory, *expected, "missing log segment").into());
            }
        }
        let last = index + 1 == catalog.logs.len() && !matches!(scan, Scan::Closed { .. });
        previous = Some(read_log(
            &mut history,
            file,
            last,
            previous,
            &snapshots,
            scan,
        )?);
    }
    if history.base.is_none()
        && let Some(first) = catalog.logs.first().filter(|file| file.sequence <= until)
    {
        return Err(first
            .corrupt(
                0,
                first.sequence,
                "missing usable snapshot or store creation",
            )
            .into());
    }
    if let Some(boundary) = history.retained {
        history.last = history.last.max(boundary.sequence);
    }
    Ok(history)
}

fn missing_log(directory: &Path, sequence: u64, detail: &'static str) -> JournalError {
    JournalError::Corrupt {
        at: JournalLocation {
            file: files::path(directory, Kind::Log, sequence),
            offset: 0,
            sequence,
        },
        detail,
    }
}

fn decode_header(
    history: &mut History,
    file: &Entry,
    kind: Kind,
    payload: &[u8],
) -> Result<SchemaDescription, JournalError> {
    let value = codec::decode(payload)
        .ok_or_else(|| file.corrupt(0, file.sequence, "invalid header JSON"))?;
    let Header { id, schema } =
        codec::header(&value, kind).map_err(|detail| file.corrupt(0, file.sequence, detail))?;
    history.identify(id, file.at(0, file.sequence))?;
    Ok(schema)
}

fn read_log(
    history: &mut History,
    file: &Entry,
    last: bool,
    previous: Option<(u64, SchemaDescription)>,
    snapshots: &BTreeMap<u64, (SchemaDescription, TraceId)>,
    scan: Scan,
) -> Result<(u64, SchemaDescription), LoadError> {
    let mut reader = Reader::open(file)?;
    let mut sequence = file.sequence;
    let schema = match reader.next(sequence)? {
        ReadFrame::Complete(frame)
            if frame.sequence == sequence && frame.synced_through == sequence - 1 =>
        {
            decode_header(history, file, Kind::Log, frame.payload)?
        }
        ReadFrame::Complete(_) => {
            return Err(file
                .corrupt(0, sequence, "header sequence differs from file name")
                .into());
        }
        ReadFrame::Damaged(detail) => {
            return Err(file.corrupt(0, sequence, detail).into());
        }
        ReadFrame::End => return Err(file.corrupt(0, sequence, "missing log header").into()),
    };
    let preceding_schema = previous
        .as_ref()
        .map(|(_, schema)| schema)
        .or_else(|| snapshots.get(&(sequence - 1)).map(|(schema, _)| schema));
    let changed = preceding_schema.is_some_and(|previous| previous != &schema);
    if file.sequence == 1 && history.base.is_none() {
        history.begin(file.at(0, 1), schema.clone(), scan);
    }
    history.segment_growth = None;
    let mut first = true;
    let mut synced_through = sequence - 1;
    while sequence <= scan.until() {
        let offset = reader.offset;
        let frame = match reader.next(sequence)? {
            ReadFrame::End => break,
            ReadFrame::Complete(frame) if frame.sequence == sequence => frame,
            ReadFrame::Complete(_) => {
                return Err(file
                    .corrupt(offset, sequence, "unexpected record sequence")
                    .into());
            }
            ReadFrame::Damaged(detail) => {
                let error = || file.corrupt(offset, sequence, detail);
                if !last || (first && (changed || sequence == 1)) {
                    return Err(error().into());
                }
                let last = reader.torn_suffix_end(sequence)?.ok_or_else(error)?;
                history.tail = Some(DamagedTail {
                    at: file.at(offset, sequence),
                    detail,
                    last,
                });
                break;
            }
        };
        if frame.synced_through < synced_through || frame.synced_through >= sequence {
            return Err(file
                .corrupt(offset, sequence, "invalid synced-through sequence")
                .into());
        }
        synced_through = frame.synced_through;
        let (commit, checkpoint) = codec::decode(frame.payload)
            .and_then(|value| codec::commit(value, &schema))
            .ok_or_else(|| file.corrupt(offset, sequence, "invalid change set payload"))?;
        if (first && changed && checkpoint.is_none())
            || (checkpoint.is_some()
                && (!first || sequence == 1 || preceding_schema == Some(&schema)))
        {
            return Err(file
                .corrupt(
                    offset,
                    sequence,
                    "schema transition requires a checkpoint at the start of a new segment",
                )
                .into());
        }
        if let Some((saved_schema, trace)) = snapshots.get(&sequence)
            && (*saved_schema != schema || *trace != commit.trace)
        {
            return Err(file
                .corrupt(
                    offset,
                    sequence,
                    "record disagrees with snapshot schema or trace",
                )
                .into());
        }
        if matches!(scan, Scan::Log | Scan::Inspect { .. }) {
            let detail = if let Some(snapshot) = &checkpoint {
                Some(LogDetail::Checkpoint(snapshot.clone()))
            } else {
                let edits: Vec<_> = commit
                    .changes
                    .iter()
                    .filter(|change| matches!(change, Change::OrderEdits { .. }))
                    .cloned()
                    .collect();
                (!edits.is_empty()).then_some(LogDetail::OrderEdits(edits))
            };
            if matches!(scan, Scan::Log) || detail.is_some() {
                history.records.push(LogRecord {
                    sequence,
                    request: commit.request,
                    now: commit.now,
                    trace: commit.trace,
                    detail,
                });
            }
        }
        if let Some(snapshot) = checkpoint {
            history.remember(
                Checkpoint {
                    at: file.at(offset, sequence),
                    snapshot,
                    trace: commit.trace,
                    now: commit.now,
                    schema: schema.clone(),
                },
                sequence,
                scan,
            )?;
        }
        history.committed_now = history.committed_now.max(commit.now);
        if history.retained.is_none_or(|base| sequence > base.sequence) {
            history.last_trace = Some(commit.trace);
            record_growth(&mut history.log_growth, commit.now, frame.size);
            record_growth(&mut history.segment_growth, commit.now, frame.size);
            history.apply(
                |state| state.apply_commit(commit.changes),
                || file.at(offset, sequence),
            )?;
        }
        first = false;
        sequence = sequence
            .checked_add(1)
            .ok_or_else(|| file.corrupt(offset, sequence, "record sequence exhausted"))?;
    }
    if first && (changed || file.sequence == 1 || !last) {
        return Err(file
            .corrupt(
                reader.offset,
                sequence,
                "missing first record in log segment",
            )
            .into());
    }
    if matches!(scan, Scan::Closed { .. }) && reader.has_more() {
        return Err(file
            .corrupt(
                reader.offset,
                sequence,
                "data after the closed segment boundary",
            )
            .into());
    }
    history.active = Some(file.path.clone());
    history.active_start = file.sequence;
    history.last = sequence - 1;
    Ok((sequence, schema))
}

pub(crate) fn record_growth(growth: &mut Option<LogGrowth>, now: u64, size: usize) {
    let growth = growth.get_or_insert(LogGrowth {
        bytes: 0,
        since: now,
    });
    growth.bytes = growth.bytes.saturating_add(size as u64);
    growth.since = growth.since.min(now);
}
