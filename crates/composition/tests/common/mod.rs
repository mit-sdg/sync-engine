use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn blog(extra: bool) -> (app::App, HashMap<String, concept::schema::Schema>) {
    let mut schemas = HashMap::new();
    for name in [
        "Accounting",
        "Posting",
        "Publishing",
        "Flagging",
        "Sessioning",
        "Categorizing",
    ] {
        let path = root()
            .join("fixtures/concepts/examples")
            .join(format!("{name}.concept"));
        add_schema(&mut schemas, &fs::read_to_string(path).unwrap());
    }
    let mut text = fs::read_to_string(root().join("fixtures/apps/examples/Blog.app")).unwrap();
    if extra {
        add_schema(&mut schemas, PROBE);
        add_schema(&mut schemas, PAIRING);
        text.push_str("  Probing\n  Pairing [Item = Probing.Entry]\n");
        text.push_str("  Sessioning as EntrySessions [Subject = Probing.Entry]\n");
    }
    let reading = app::read(&text, &schemas);
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    (reading.app.unwrap(), schemas)
}

fn add_schema(schemas: &mut HashMap<String, concept::schema::Schema>, text: &str) {
    let reading = concept::read(text);
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let schema = reading.schema.unwrap();
    schemas.insert(schema.concept.clone(), schema);
}

const PROBE: &str = "\
concept Probing

purpose
  Observe lookups and missing inputs.

principle
  Ada adds an entry. Reading the entry shows the value, if there is one.

state
  a set of Entries (Entry) with
    an optional Email

actions
  add(email: optional Email) : (Entry, email: optional Email)
    refuses Rejected
  touch(Entry)
  remove(Entry)
  stash(items: seq of Entry)
  hide(Entry)
    refuses EntryNotFound
  set(Entry, email: optional Email)

queries
  isKnown(Entry) : (known: Boolean)
  emailOf(Entry) : (email: optional Email)
  lookup(items: seq of Entry) : optional (Entry)
  entry(Entry) : optional (Entry, email: optional Email)
  entries() : many (Entry, email: optional Email)
  search(Email) : many (Entry)
";

const PAIRING: &str = "\
concept Pairing [Item]

purpose
  Associate items with email addresses.

principle
  Ada associates an item with her email.

state
  a set of Pairs with
    an Item
    an optional Email

actions
  pair(Item, email: optional Email)
";
