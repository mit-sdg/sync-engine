use engine::{
    persistence::{
        LoadError,
        migration::{Migration, Migrations, Result, SchemaVersion, Step},
    },
    wire::{Value, Wire, WireCx},
};

use crate::{generated::App, sessioning::values::TokenHash};

const HISTORY: &[SchemaVersion<'_>] = &[
    SchemaVersion {
        version: "0001",
        json: include_bytes!("../schema/0001.json"),
    },
    SchemaVersion {
        version: "0002",
        json: include_bytes!("../schema/0002.json"),
    },
    SchemaVersion {
        version: "0003",
        json: include_bytes!("../schema/0003.json"),
    },
    SchemaVersion {
        version: "0004",
        json: include_bytes!("../schema/0004.json"),
    },
    SchemaVersion {
        version: "0005",
        json: include_bytes!("../schema/0005.json"),
    },
    SchemaVersion {
        version: "0006",
        json: include_bytes!("../schema/0006.json"),
    },
    SchemaVersion {
        version: "0007",
        json: include_bytes!("../schema/0007.json"),
    },
];

const STEPS: &[Step] = &[
    Step {
        from: "0001",
        to: "0002",
        run: mail_delivery,
    },
    Step {
        from: "0003",
        to: "0004",
        run: relationship_shapes,
    },
    Step {
        from: "0004",
        to: "0005",
        run: account_profiles,
    },
    Step {
        from: "0005",
        to: "0006",
        run: hash_session_tokens,
    },
    Step {
        from: "0006",
        to: "0007",
        run: forum_order,
    },
];

pub(crate) fn history() -> Result<Migrations<'static>> {
    Migrations::new(HISTORY, STEPS, &App::schema_description())
}

fn mail_delivery(m: &mut Migration<'_>) -> Result<()> {
    m.rows("Mailing.Messages", |old, new| {
        new.copy(
            old,
            ["key", "recipient", "subject", "text", "html", "createdAt"],
        )?;
        new.set("generation", 1)?;
        new.set("attempts", 0)?;
        match old.get("sentAt") {
            Some(at) => new.stage("stage", "Sent", [("sentAt", at)]),
            None => new.stage("stage", "Queued", []),
        }
    })
}

fn relationship_shapes(m: &mut Migration<'_>) -> Result<()> {
    m.move_rows(
        "Tagging.TagLists",
        "Tagging.Targets",
        "target",
        |old, new| new.copy(old, ["applied"]),
    )?;
    m.move_rows(
        "Linking.LinkLists",
        "Linking.Sources",
        "source",
        |old, new| new.copy(old, ["links"]),
    )
}

fn account_profiles(m: &mut Migration<'_>) -> Result<()> {
    m.backfill_parameter("Authenticating.Users", "Profiling.Users", |old, new| {
        let username = old.get("username").ok_or_else(|| {
            engine::persistence::LoadError::Migration("Missing account username".into())
        })?;
        new.set("displayName", username)?;
        new.set("bio", "")?;
        new.set("avatar", "")?;
        new.copy(old, ["email"])
    })?;
    m.rows("Authenticating.Users", |old, new| {
        new.copy(old, ["username", "passwordVerifier"])?;
        old.drop("email")
    })
}

fn hash_session_tokens(m: &mut Migration<'_>) -> Result<()> {
    m.rows("Sessioning.Sessions", |old, new| {
        let token = old
            .get("token")
            .ok_or_else(|| LoadError::Migration("Missing token".into()))?;
        let Value::String(token) = &*token else {
            return Err(LoadError::Migration("Expected token text".into()));
        };
        new.copy(old, ["user", "expiresAt"])?;
        new.set("tokenHash", TokenHash::of(token).encode(&WireCx::default()))?;
        old.drop("token")
    })
}

fn forum_order(m: &mut Migration<'_>) -> Result<()> {
    for block in [
        "Posting.Posts",
        "Reacting.Reactions",
        "Subscribing.Subscriptions",
        "Notifying.Notifications",
        "Tracking.Registrations",
        "Mailing.Messages",
        "Timing.Jobs",
    ] {
        m.order_by_identity(block)?;
    }
    Ok(())
}

#[test]
fn schema_history_is_current() {
    assert!(history().is_ok(), "{:?}", history().err());
}

#[test]
fn registered_steps_produce_the_same_rows_on_retry() {
    use engine::persistence::SchemaDescription;

    for step in STEPS {
        let fixture = match step.from {
            "0001" => "pre-drivers-store",
            "0003" | "0004" => "pre-relationship-shapes-store",
            "0005" => "pre-hashed-tokens-store",
            "0006" => "pre-forum-order-store",
            other => panic!("Supply a fixture for step {other} to {}", step.to),
        };
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fixture);
        let index = HISTORY
            .iter()
            .position(|entry| entry.version == step.from)
            .unwrap();
        let target = SchemaDescription::from_json(HISTORY[index + 1].json).unwrap();
        let migrations = Migrations::new(
            &HISTORY[index..=index + 1],
            std::slice::from_ref(step),
            &target,
        )
        .unwrap();
        let run = || {
            let mut loaded = persistence::read_state(&directory).unwrap();
            if step.from == "0004" {
                let former = SchemaDescription::from_json(HISTORY[index].json).unwrap();
                let previous =
                    Migrations::new(&HISTORY[index - 1..=index], &STEPS[1..2], &former).unwrap();
                assert!(
                    previous
                        .migrate(&mut loaded.state, &former, &[], loaded.committed_now)
                        .unwrap()
                );
            }
            assert_eq!(
                loaded.state.schema,
                SchemaDescription::from_json(HISTORY[index].json).unwrap(),
                "Supply a fixture for step {} to {}",
                step.from,
                step.to,
            );
            assert!(
                migrations
                    .migrate(&mut loaded.state, &target, &[], loaded.committed_now)
                    .unwrap()
            );
            loaded.state
        };
        assert_eq!(run(), run(), "{} to {}", step.from, step.to);
    }
}
