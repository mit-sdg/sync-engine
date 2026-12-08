#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, error::Error, future, io, process::ExitCode, str::FromStr, time::Duration};

use engine::wire::{Value, Wire, WireCx};
use forum::{Computing, authenticating::values::PasswordVerifier};
use transport_http::{ServeError, Settings, install_panic_hook, serve};

fn main() -> Result<ExitCode, Box<dyn Error>> {
    install_panic_hook();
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
    match serve(
        move |now, seed, entropy| forum::start(computing, now, seed, entropy),
        forum::http(),
        settings,
        future::pending(),
    ) {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(ServeError::WriterStopped) => Ok(ExitCode::FAILURE),
        Err(error) => Err(error.into()),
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
