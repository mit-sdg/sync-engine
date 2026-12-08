// Account bootstrap adapted from the forum benchmark seed. The public HTTP
// contract can register the initial admin, but has no student registration.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    env,
    error::Error,
    fs::File,
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use engine::wire::{Value, Wire};
use forum::{
    Computing,
    authenticating::values::{Email, Password, Username},
    generated::HostingForumOrConversingConversationId,
    profiling::values::DisplayName,
    roling::values::{Capability, Name},
};

fn main() -> Result<(), Box<dyn Error>> {
    let directory = PathBuf::from(env::args_os().nth(1).ok_or("expected data directory")?);
    if directory.exists() {
        return Err("seed requires a fresh data directory".into());
    }
    let now = u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis())?;
    let mut entropy = File::open("/dev/urandom")?;
    let journal = persistence::open(directory, persistence::OpenMode::CreateIfMissing)?;
    let mut app = forum::start_with_journal(
        Computing::new("http://localhost:8080".into(), None),
        now,
        1,
        move |bytes| {
            entropy
                .read_exact(bytes)
                .map_err(|_| engine::EntropyUnavailable)
        },
        Some(journal),
    )?;

    let wire = app.wire().clone();
    let mut output = io::stdout().lock();
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let line = line?;
        let fields: Vec<_> = line.split('\t').collect();
        let [username, password, display_name, email] = fields.as_slice() else {
            return Err("expected tab-separated username, password, display name and email".into());
        };
        let email = Email((*email).into());
        let user = app
            .without_reactions(now, index as u64 + 2, |d| {
                let user = d.authenticating.register(
                    Username((*username).into()),
                    Password((*password).into()),
                    email.clone(),
                )?;
                d.profiling
                    .create_profile(user, DisplayName((*display_name).into()), email)?;
                if index == 0 {
                    let capabilities = [
                        "administer",
                        "moderate",
                        "pin",
                        "roster:manage",
                        "late-days:manage",
                        "calendar:view-staff",
                        "student-notes:manage",
                    ]
                    .map(|name| Capability(name.into()))
                    .to_vec();
                    let role = d
                        .roling
                        .ensure_role(Name("administrator".into()), capabilities)?;
                    let scope = HostingForumOrConversingConversationId::decode(
                        &d.hosting.forum()?.encode(&wire),
                        &wire,
                    )
                    .map_err(|_| "BadInput")?;
                    d.roling.ensure_grant(user, scope, role)?;
                }
                Ok(user)
            })
            .map_err(|error| format!("seed account {username}: {error:?}"))?;
        let Value::String(wire_id) = user.encode(app.wire()) else {
            return Err("expected a string user identity".into());
        };
        writeln!(output, "{wire_id}")?;
    }
    Ok(())
}
