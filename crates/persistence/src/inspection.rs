use std::{
    collections::BTreeMap,
    env,
    error::Error,
    io::{self, Write},
    path::Path,
};

use engine::{
    persistence::{Change, Replay},
    wire::{Value, object_from},
};

use crate::{
    codec,
    files::{self, catalog},
    recovery::{Retain, scan},
};

const USAGE: &str = "Usage: persistence (dump|log|verify) <directory> [--until <sequence>]";

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [command, directory, rest @ ..] = arguments.as_slice() else {
        return Err(USAGE.into());
    };
    let (command, until) = match (command.to_str(), rest) {
        (Some(command @ ("dump" | "log" | "verify")), []) => (command, None),
        (Some("dump"), [flag, sequence]) if flag == "--until" => (
            "dump",
            Some(sequence.to_str().ok_or(USAGE)?.parse::<u64>()?),
        ),
        _ => return Err(USAGE.into()),
    };
    let directory = Path::new(directory);
    let history = scan(directory, &catalog(directory)?, Retain::History)?;
    if history.active.is_none() {
        return Err(files::io_error(directory, "verify", "missing store creation (log-1)").into());
    }
    for warning in &history.damaged_snapshots {
        eprintln!("Warning: {warning}; damaged snapshot");
    }
    if let Some(warning) = &history.tail {
        eprintln!("Warning: {warning}; damaged final record after the recoverable prefix");
    }

    let mut output = io::stdout().lock();
    match command {
        "dump" => {
            let until = until.unwrap_or(history.last);
            if until > history.last {
                return Err(format!(
                    "Sequence {until} is missing; last recoverable sequence is {}",
                    history.last
                )
                .into());
            }
            let replay = history
                .replay(until)
                .ok_or_else(|| format!("Sequence {until} precedes the retained store history"))?;
            write_json(&mut output, &state(replay, until))?;
        }
        "log" => {
            for record in history.records {
                write_json(
                    &mut output,
                    &object_from([
                        ("sequence", codec::number(record.sequence)),
                        ("request", Value::String(record.commit.request)),
                        ("time", codec::number(record.commit.now)),
                        ("trace", codec::number(record.commit.trace.0)),
                    ]),
                )?;
            }
        }
        _ => writeln!(output, "Recoverable through sequence {}", history.last)?,
    }
    Ok(())
}

fn write_json(output: &mut impl Write, value: &Value) -> Result<(), Box<dyn Error>> {
    output.write_all(&codec::encode(value)?)?;
    output.write_all(b"\n")?;
    Ok(())
}

#[derive(Default)]
struct BlockState {
    counter: Option<u64>,
    rows: BTreeMap<String, Value>,
    singleton: Option<Option<Value>>,
    order: Option<Vec<String>>,
}

fn state(replay: Replay, sequence: u64) -> Value {
    let mut blocks = BTreeMap::<String, BlockState>::new();
    for change in replay
        .snapshot
        .into_iter()
        .flat_map(|snapshot| snapshot.state)
        .chain(replay.changes.into_iter().flat_map(|commit| commit.changes))
    {
        match change {
            Change::Counter { block, last } => {
                blocks.entry(block).or_default().counter = Some(last)
            }
            Change::Row { block, id, value } => {
                let rows = &mut blocks.entry(block).or_default().rows;
                if let Some(value) = value {
                    rows.insert(id, value);
                } else {
                    rows.remove(&id);
                }
            }
            Change::Singleton { block, value } => {
                blocks.entry(block).or_default().singleton = Some(value)
            }
            Change::Order { block, members } => {
                blocks.entry(block).or_default().order = Some(members)
            }
        }
    }
    let state = replay
        .schema
        .blocks
        .into_iter()
        .map(|declaration| {
            let mut fields = Vec::new();
            let block = blocks.remove(&declaration.name).unwrap_or_default();
            if let Some(counter) = block.counter {
                fields.push(("counter", codec::number(counter)));
            }
            if let Some(singleton) = block.singleton {
                fields.push(("singleton", singleton.unwrap_or(Value::Null)));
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
    object_from([
        ("sequence", codec::number(sequence)),
        ("state", Value::Object(state)),
    ])
}
