#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, error::Error, future, io, str::FromStr};

use engine::wire::{Value, Wire, WireCx};
use forum::{Computing, authenticating::values::PasswordVerifier};
use transport_http::{Settings, serve};

fn main() -> Result<(), Box<dyn Error>> {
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
    serve(
        move |now, seed, entropy| forum::start(computing, now, seed, entropy),
        forum::http(),
        settings,
        future::pending(),
    )?;
    Ok(())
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

fn invalid_setting(name: &str, error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, format!("{name}: {error}"))
}
