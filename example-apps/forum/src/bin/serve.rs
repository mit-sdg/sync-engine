#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "serve/snapshots.rs"]
mod snapshots;

use std::{
    env,
    error::Error,
    future,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    str::FromStr,
    time::Duration,
};

use engine::wire::{Value, Wire, WireCx};
use forum::{Computing, authenticating::values::PasswordVerifier};
use persistence::OpenMode;
use transport_http::{Settings, install_panic_hook, report_fatal, serve};

fn main() -> ExitCode {
    install_panic_hook();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report_fatal(format_args!("Forum server failed: {error}"));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [] => {}
        [command, path] if command == "schema" => {
            let json = forum::generated::App::schema_description()
                .to_json()
                .ok_or_else(|| io::Error::other("Cannot encode schema description"))?;
            std::fs::write(path, json)?;
            return Ok(());
        }
        [command, flag, directory] if command == "verify" && flag == "--migrate" => {
            let report = forum::verify_migration(persistence::read_state(directory)?)?;
            let mut output = io::stdout().lock();
            for (label, blocks) in [("Before", report.before), ("After", report.after)] {
                writeln!(output, "{label}")?;
                for block in blocks {
                    writeln!(output, "{}: {}", block.block, block.rows)?;
                    for (stage, count) in block.stages {
                        writeln!(output, "  {stage}: {count}")?;
                    }
                }
            }
            return Ok(());
        }
        _ => {
            return Err(
                "Usage: serve | serve schema <file> | serve verify --migrate <directory>".into(),
            );
        }
    }
    let mut settings = Settings::default();
    settings.bind = setting("FORUM_BIND", settings.bind)?;
    settings.public_origin = setting("FORUM_PUBLIC_ORIGIN", settings.public_origin)?;
    let origins = setting("FORUM_ALLOWED_ORIGINS", String::new())?;
    if !origins.trim().is_empty() {
        settings.allowed_origins = origins
            .split(',')
            .map(|origin| origin.trim().into())
            .collect();
    }
    settings.cross_origin_credentials = settings
        .allowed_origins
        .iter()
        .any(|origin| origin != &settings.public_origin);
    settings.body_limit = setting("FORUM_BODY_LIMIT", settings.body_limit)?;
    settings.connection_limit = setting("FORUM_CONNECTION_LIMIT", settings.connection_limit)?;
    settings.header_timeout = timeout("FORUM_HEADER_TIMEOUT_MS", settings.header_timeout)?;
    settings.body_timeout = timeout("FORUM_BODY_TIMEOUT_MS", settings.body_timeout)?;
    settings.queue_timeout = timeout("FORUM_QUEUE_TIMEOUT_MS", settings.queue_timeout)?;
    settings.response_timeout = timeout("FORUM_RESPONSE_TIMEOUT_MS", settings.response_timeout)?;
    settings.request_key_retention = timeout(
        "FORUM_REQUEST_KEY_RETENTION_MS",
        settings.request_key_retention,
    )?;
    settings.commit_batch_writes =
        setting("FORUM_COMMIT_BATCH_WRITES", settings.commit_batch_writes)?;
    settings.commit_batch_age = timeout("FORUM_COMMIT_BATCH_MS", settings.commit_batch_age)?;
    settings.reader_threads = setting("FORUM_READER_THREADS", settings.reader_threads)?;
    settings.queue_size = setting("FORUM_QUEUE_SIZE", settings.queue_size)?;

    let verifier = match env::var("FORUM_SETUP_VERIFIER") {
        Ok(text) => Some(
            PasswordVerifier::decode(&Value::String(text), &WireCx::default())
                .map_err(|error| invalid_setting("FORUM_SETUP_VERIFIER", error))?,
        ),
        Err(env::VarError::NotPresent) => None,
        Err(error) => return Err(invalid_setting("FORUM_SETUP_VERIFIER", error).into()),
    };
    let computing = Computing::new(settings.public_origin.clone(), verifier);
    let directory = data_directory()?;
    let mode = match env::var("FORUM_CREATE_STORE") {
        Ok(value) if value == "1" && directory.is_some() => OpenMode::CreateIfMissing,
        Ok(value) if value == "1" => {
            return Err(invalid_setting(
                "FORUM_CREATE_STORE",
                "set FORUM_DATA_DIR to create a store",
            )
            .into());
        }
        Err(env::VarError::NotPresent) => OpenMode::Existing,
        _ => return Err(invalid_setting("FORUM_CREATE_STORE", "expected 1 or unset").into()),
    };
    let mail_directory = env::var_os("FORUM_MAIL_DIR").map(PathBuf::from);
    let has_store = directory.is_some();
    let mail_directory =
        mail_directory.or_else(|| directory.as_ref().map(|path| path.join("mail")));
    let (journal, _schedule) = if let Some(directory) = &directory {
        let limit = setting("FORUM_SNAPSHOT_LOG_BYTES", 64_000_000_u64)?;
        if limit == 0 {
            return Err(invalid_setting("FORUM_SNAPSHOT_LOG_BYTES", "must be positive").into());
        }
        let journal = persistence::open(directory, mode)?;
        if let Some(spool) = &mail_directory {
            match spool.canonicalize() {
                Ok(spool) if spool == directory.canonicalize()? => {
                    return Err(invalid_setting(
                        "FORUM_MAIL_DIR",
                        "must differ from FORUM_DATA_DIR",
                    )
                    .into());
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(invalid_setting("FORUM_MAIL_DIR", error).into()),
            }
        }
        let schedule = snapshots::Schedule::start(&mut settings, limit)?;
        (Some(journal), Some(schedule))
    } else {
        report_fatal(format_args!(
            "Warning: FORUM_IN_MEMORY=1, forum writes are temporary"
        ));
        (None, None)
    };
    let provider = match (has_store, mail_directory) {
        (true, Some(directory)) => forum::drivers::FileProvider::new(directory)?,
        (_, directory) => forum::drivers::FileProvider::temporary(directory)?,
    };
    settings.drivers = vec![forum::drivers::timing(), forum::drivers::mail(provider)];
    let on_listening = settings.on_listening;
    settings.on_listening = Box::new(move |address, writer| {
        let _ = writeln!(io::stdout().lock(), "Forum listening on {address}");
        on_listening(address, writer);
    });
    serve(
        move |now, seed, entropy| {
            forum::start_with_journal(
                computing,
                now,
                seed,
                entropy,
                journal.map(|journal| journal as Box<dyn engine::persistence::Journal>),
            )
        },
        forum::http(),
        settings,
        future::pending(),
    )?;
    Ok(())
}

fn data_directory() -> io::Result<Option<PathBuf>> {
    let directory = env::var_os("FORUM_DATA_DIR");
    match env::var("FORUM_IN_MEMORY") {
        Ok(value) if value == "1" && directory.is_none() => Ok(None),
        Ok(value) if value == "1" => Err(invalid_setting(
            "FORUM_IN_MEMORY",
            "unset FORUM_DATA_DIR to run in memory",
        )),
        Err(env::VarError::NotPresent) => match directory {
            Some(path) if !path.is_empty() => Ok(Some(path.into())),
            _ => Err(invalid_setting(
                "FORUM_DATA_DIR",
                "set a data directory or explicitly set FORUM_IN_MEMORY=1",
            )),
        },
        _ => Err(invalid_setting("FORUM_IN_MEMORY", "expected 1 or unset")),
    }
}

fn setting<T: FromStr>(name: &str, default: T) -> io::Result<T> {
    match env::var(name) {
        Ok(value) => value
            .parse()
            .map_err(|_| invalid_setting(name, "invalid value")),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(invalid_setting(name, error)),
    }
}

fn timeout(name: &str, default: Duration) -> io::Result<Duration> {
    setting(name, default.as_millis() as u64).map(Duration::from_millis)
}

fn invalid_setting(name: &str, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, format!("{name}: {error}"))
}
