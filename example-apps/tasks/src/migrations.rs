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
];

const STEPS: &[Step] = &[Step {
    from: "0001",
    to: "0002",
    run: order_tasks_and_hash_sessions,
}];

pub(crate) fn history() -> Result<Migrations<'static>> {
    Migrations::new(HISTORY, STEPS, &App::schema_description())
}

fn order_tasks_and_hash_sessions(m: &mut Migration<'_>) -> Result<()> {
    m.order_by_identity("Tasking.Tasks")?;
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
