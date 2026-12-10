use std::{
    env,
    error::Error,
    io::{self, Write},
    mem,
    path::Path,
};

use engine::{
    persistence::StoredState,
    wire::{Value, json, object_from},
};

use crate::{
    codec,
    files::{self, catalog},
    recovery::{LogDetail, LogRecord, Scan, scan},
};

const USAGE: &str = "Usage: persistence dump <directory> [--until <sequence>]
       persistence log <directory>
       persistence verify <directory> [--expect <sequence>]";

enum Command {
    Dump(Option<u64>),
    Log,
    Verify(Option<u64>),
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [command, directory, rest @ ..] = arguments.as_slice() else {
        return Err(USAGE.into());
    };
    let command = match (command.to_str(), rest) {
        (Some("dump"), []) => Command::Dump(None),
        (Some("dump"), [flag, sequence]) if flag == "--until" => {
            Command::Dump(Some(sequence.to_str().ok_or(USAGE)?.parse()?))
        }
        (Some("log"), []) => Command::Log,
        (Some("verify"), []) => Command::Verify(None),
        (Some("verify"), [flag, sequence]) if flag == "--expect" => {
            Command::Verify(Some(sequence.to_str().ok_or(USAGE)?.parse()?))
        }
        _ => return Err(USAGE.into()),
    };
    let mode = match command {
        Command::Log => Scan::Log,
        Command::Dump(Some(until)) => Scan::Inspect { until },
        _ => Scan::Inspect { until: u64::MAX },
    };
    let directory = Path::new(directory);
    let catalog = catalog(directory)?;
    if let Command::Dump(Some(until)) = command
        && let Some(first) = catalog
            .logs
            .first()
            .into_iter()
            .chain(catalog.snapshots.first())
            .map(|file| file.sequence)
            .min()
        && until < first
    {
        return Err(format!("Sequence {until} precedes the retained store history").into());
    }
    let mut history = scan(directory, &catalog, mode)?;
    if history.last == 0 && !matches!(command, Command::Dump(Some(_))) {
        return Err(files::io_error(directory, "verify", "missing store creation (log-1)").into());
    }
    for warning in &history.damaged_snapshots {
        eprintln!("Warning: {warning}; damaged snapshot");
    }
    if let Some(warning) = &history.tail {
        eprintln!("Warning: {warning}; damaged log suffix after the recoverable prefix");
    }

    let mut output = io::stdout().lock();
    match command {
        Command::Dump(until) => {
            let until = until.unwrap_or(history.last);
            if until > history.last {
                return Err(format!(
                    "Sequence {until} is missing; last recoverable sequence is {}",
                    history.last
                )
                .into());
            }
            let records = mem::take(&mut history.records);
            let loaded = history.into_state()?.ok_or("missing recoverable state")?;
            let value = state(loaded.state, until, records);
            output.write_all(
                &json::encode_dump(&value).ok_or(engine::persistence::JournalError::Encoding)?,
            )?;
            output.write_all(b"\n")?;
        }
        Command::Log => {
            for record in history.records {
                let mut fields = vec![
                    ("sequence", codec::number(record.sequence)),
                    ("request", Value::String(record.request)),
                    ("time", codec::number(record.now)),
                    ("trace", codec::number(record.trace.0)),
                ];
                fields.extend(record.detail.map(detail_value));
                write_json(&mut output, &object_from(fields))?;
            }
        }
        Command::Verify(expect) => {
            let last = history.last;
            let records = mem::take(&mut history.records);
            history.into_state()?.ok_or("missing recoverable state")?;
            if let Some(expected) = expect
                && last < expected
            {
                return Err(format!(
                    "Expected sequence {expected}; last recoverable sequence is {last}"
                )
                .into());
            }
            writeln!(output, "Recoverable through sequence {last}")?;
            for record in records {
                if let Some(detail) = record.detail {
                    write_json(&mut output, &detail_record(record.sequence, detail))?;
                }
            }
        }
    }
    Ok(())
}

fn write_json(output: &mut impl Write, value: &Value) -> Result<(), Box<dyn Error>> {
    output.write_all(&codec::encode(value)?)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn detail_value(detail: LogDetail) -> (&'static str, Value) {
    match detail {
        LogDetail::OrderEdits(edits) => ("orderEdits", codec::changes_value(&edits)),
        LogDetail::Checkpoint(snapshot) => ("checkpoint", codec::changes_value(&snapshot.state)),
    }
}

fn detail_record(sequence: u64, detail: LogDetail) -> Value {
    object_from([("sequence", codec::number(sequence)), detail_value(detail)])
}

fn state(
    StoredState { schema, mut blocks }: StoredState,
    sequence: u64,
    records: Vec<LogRecord>,
) -> Value {
    let state = schema
        .blocks
        .into_iter()
        .map(|declaration| {
            let mut fields = Vec::new();
            let block = blocks.remove(&declaration.name).unwrap_or_default();
            if let Some(counter) = block.counter {
                fields.push(("counter", codec::number(counter)));
            }
            if let Some(singleton) = block.singleton {
                fields.push(("singleton", Value::Bool(singleton.is_some())));
                if let Some(value) = singleton {
                    fields.push(("value", value));
                }
            } else {
                fields.push(("rows", Value::Object(block.rows.into_iter().collect())));
            }
            if let Some(order) = block.order {
                fields.push((
                    "order",
                    Value::List(order.into_iter().map(Value::String).collect()),
                ));
            }
            (declaration.name, object_from(fields))
        })
        .collect();
    let mut fields = vec![
        ("sequence", codec::number(sequence)),
        ("state", Value::Object(state)),
    ];
    let mut edits = Vec::new();
    let mut transitions = Vec::new();
    for record in records {
        if let Some(detail) = record.detail {
            let entries = match detail {
                LogDetail::OrderEdits(_) => &mut edits,
                LogDetail::Checkpoint(_) => &mut transitions,
            };
            entries.push(detail_record(record.sequence, detail));
        }
    }
    if !edits.is_empty() {
        fields.push(("orderEdits", Value::List(edits)));
    }
    if !transitions.is_empty() {
        fields.push(("transitions", Value::List(transitions)));
    }
    object_from(fields)
}
