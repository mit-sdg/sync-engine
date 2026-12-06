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
fn the_first_classification_field_in_a_declaring_block_uses_the_stage_enum() {
    let rust = generate(
        r#"concept Publishing

purpose
  Track publication.

principle
  A draft can be published.

state
  a set of Posts with
    a prior Status
    a Status is Draft or Published
  a set of Published Posts with
    a publishedAt Time

actions
  act ()
"#,
    );
    assert!(rust.contains("pub prior: PostStatus,"));
    assert!(rust.contains("pub status: Status,"));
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
    a nəşrVaxtı Time
    a nəşr_vaxtı Time
    a aͺCode Time

actions
  act ()
"#,
    );
    for line in [
        "pub mod r#type {",
        "pub struct _Self(::engine::Ref);",
        "pub _self: _Self,",
        "pub r#type: values::Time,",
        "pub nəşr_vaxtı: values::Time,",
        "pub nəşr_vaxtı_2: values::Time,",
        "_37a_",
    ] {
        assert!(rust.contains(line), "missing {line:?} in {rust}");
    }
}
