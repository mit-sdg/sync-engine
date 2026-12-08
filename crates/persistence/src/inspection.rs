use std::{
    env,
    error::Error,
    io::{self, Write},
    path::Path,
};

use engine::{
    persistence::StoredState,
    wire::{Value, object_from},
};

use crate::{
    codec,
    files::{self, catalog},
    recovery::{Scan, scan},
};

const USAGE: &str = "Usage: persistence dump <directory> [--until <sequence>]
       persistence log <directory>
       persistence verify <directory> [--expect <sequence>]";

enum Command {
    Dump(Option<u64>),
    Log,
    Verify(Option<u64>),
}

pub(crate) fn run() -> Result<(), Box<dyn Error>> {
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
        Command::Dump(Some(until)) => Scan::Replay { until },
        _ => Scan::Replay { until: u64::MAX },
    };
    let directory = Path::new(directory);
    let history = scan(directory, &catalog(directory)?, mode)?;
    if history.last == 0 && !matches!(command, Command::Dump(Some(_))) {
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
        Command::Dump(until) => {
            let until = until.unwrap_or(history.last);
            if until > history.last {
                return Err(format!(
                    "Sequence {until} is missing; last recoverable sequence is {}",
                    history.last
                )
                .into());
            }
            let replay = history
                .replay()
                .ok_or_else(|| format!("Sequence {until} precedes the retained store history"))?;
            write_json(&mut output, &state(replay.into_state()?, until))?;
        }
        Command::Log => {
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
        Command::Verify(expect) => {
            let last = history.last;
            history
                .replay()
                .ok_or("missing recoverable state")?
                .into_state()?
                .verify_identities()?;
            if let Some(expected) = expect
                && last < expected
            {
                return Err(format!(
                    "Expected sequence {expected}; last recoverable sequence is {last}"
                )
                .into());
            }
            writeln!(output, "Recoverable through sequence {last}")?;
        }
    }
    Ok(())
}

fn write_json(output: &mut impl Write, value: &Value) -> Result<(), Box<dyn Error>> {
    output.write_all(&codec::encode(value)?)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn state(StoredState { schema, mut blocks }: StoredState, sequence: u64) -> Value {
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
    object_from([
        ("sequence", codec::number(sequence)),
        ("state", Value::Object(state)),
    ])
}
