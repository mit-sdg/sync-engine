use engine::persistence::migration::{Migration, Migrations, Result, SchemaVersion, Step};

use crate::generated::App;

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
            "0003" => "pre-relationship-shapes-store",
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
