use spec::Severity;

fn generate(source: &str) -> String {
    let reading = spec::read(source);
    assert!(
        reading
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != Severity::Error),
        "{:?}",
        reading.diagnostics
    );
    codegen::generate(&reading.schema.unwrap())
}

#[test]
fn only_the_field_that_defines_stages_uses_the_stage_enum() {
    let rust = generate(
        r#"concept Publishing

purpose
  Track publication.

principle
  A draft can be published.

state
  a set of Posts with
    a prior Status
    a workflow Status is Draft or Published
  a set of Published Posts with
    a publishedAt Time

actions
  act ()
"#,
    );
    assert!(rust.contains("pub prior: Status,"));
    assert!(rust.contains("pub workflow: PostStatus,"));
}

#[test]
fn rust_names_handle_keywords_and_snake_case_collisions() {
    let rust = generate(
        r#"concept Type [Self]

purpose
  Test Rust names.

principle
  Nothing happens.

state
  a set of Posts with
    a Self
    a type Time
    an abstract Time
    a final Time
    an override Time
    a nəşrVaxtı Time
    a nəşr_vaxtı Time
    a aͺCode Time

actions
  act ()
"#,
    );
    for line in [
        "pub struct _Self(engine::Ref);",
        "pub _self: _Self,",
        "pub r#type: values::Time,",
        "pub r#abstract: values::Time,",
        "pub r#final: values::Time,",
        "pub r#override: values::Time,",
        "pub nəşr_vaxtı: values::Time,",
        "pub nəşr_vaxtı_field: values::Time,",
        "_37a_",
    ] {
        assert!(rust.contains(line), "missing {line:?} in {rust}");
    }
}

#[test]
fn plain_locals_do_not_capture_state_handles_or_stage_fields() {
    let rust = generate(
        r#"concept PlainNames [Output]

purpose
  Test generated local names.

principle
  Select outputs and complete tasks.

state
  a set of Outputs
  a set of Picked Outputs
  an optional Members_0
  an optional Store
  a set of Row (Entry) with
    an optional Code
  a set of Done Row with
    a value Code
    unique code and value
  a set of Tasks with
    a Status is Done or Todo
  a set of Done Tasks with
    an optional facts Entry
    an edit seq of Code

actions
  act ()
"#,
    );
    for line in [
        "pub fn new(store: &mut engine::Store)",
        "store: store_field,",
        "members_0: members_0_field,",
        "engine::TableSource::Subset(members_0)",
        "move |row, flow, id, facts|",
        "let base = row_field.get(flow, id);",
        "engine::KeyPart::new(&row.value)",
        "TaskStatus::Done { facts: field_",
        "{ edit: field, .. }",
    ] {
        assert!(rust.contains(line), "missing {line:?} in {rust}");
    }
    assert!(!rust.contains("__"), "{rust}");
}
