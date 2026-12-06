//! The header and the sections.

mod common;

use common::kinds;
use spec::Kind;

const COMPLETE: &str = "\
concept Publishing [Item]

purpose
  Let an item be prepared in private,
  made public, and later withdrawn.

principle
  Ari drafts a post.

  Later she publishes it.

state
  a set of Items with
    a Title

actions
  publish (item: Item)
    requires a draft
";

#[test]
fn a_complete_concept_reads_without_diagnostics() {
    let reading = spec::read(COMPLETE);
    assert_eq!(kinds(&reading), vec![]);
    let concept = reading.concept.expect("a concept");
    assert_eq!(concept.name.text, "Publishing");
    let parameters: Vec<&str> = concept
        .parameters
        .iter()
        .map(|name| name.text.as_str())
        .collect();
    assert_eq!(parameters, vec!["Item"]);
    assert!(concept.queries.is_none(), "queries may be left out");
}

#[test]
fn a_concept_may_have_no_parameters() {
    let reading = spec::read(&COMPLETE.replace("concept Publishing [Item]", "concept Publishing"));
    assert_eq!(kinds(&reading), vec![]);
    assert!(reading.concept.expect("a concept").parameters.is_empty());
}

#[test]
fn prose_keeps_paragraphs_and_joins_wrapped_lines() {
    let concept = spec::read(COMPLETE).concept.expect("a concept");
    assert_eq!(
        concept.purpose.text,
        "Let an item be prepared in private, made public, and later withdrawn."
    );
    assert_eq!(
        concept.principle.text,
        "Ari drafts a post.\n\nLater she publishes it."
    );
}

#[test]
fn actions_are_kept_as_written_for_now() {
    let concept = spec::read(COMPLETE).concept.expect("a concept");
    assert_eq!(
        concept.actions.text,
        "publish (item: Item)\n  requires a draft"
    );
}

#[test]
fn a_header_needs_an_uppercase_concept_name() {
    let reading = spec::read(&COMPLETE.replace("concept Publishing", "concept publishing"));
    assert_eq!(kinds(&reading), vec![Kind::MalformedHeader]);
    assert!(reading.concept.is_none());
}

#[test]
fn a_file_that_starts_with_a_section_has_no_header() {
    let source = COMPLETE.replace("concept Publishing [Item]\n\n", "");
    assert_eq!(kinds(&spec::read(&source)), vec![Kind::MissingHeader]);
}

#[test]
fn an_unknown_section_suggests_the_closest_one() {
    let reading = spec::read(&COMPLETE.replace("principle", "Principle"));
    let unknown = reading
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.kind == Kind::UnknownSection);
    let hint = unknown
        .and_then(|diagnostic| diagnostic.hint.clone())
        .unwrap_or_default();
    assert!(hint.contains("`principle`"), "hint was: {hint}");
}

#[test]
fn sections_go_in_order_and_appear_once() {
    let swapped = COMPLETE
        .replace("purpose", "SWAP")
        .replace("principle", "purpose")
        .replace("SWAP", "principle");
    assert!(kinds(&spec::read(&swapped)).contains(&Kind::SectionOutOfOrder));

    let twice = format!("{COMPLETE}\nactions\n  again ()\n");
    assert!(kinds(&spec::read(&twice)).contains(&Kind::DuplicateSection));
}

#[test]
fn every_section_but_queries_is_required() {
    let without_actions = COMPLETE
        .split("\nactions")
        .next()
        .unwrap_or_default()
        .to_string();
    assert_eq!(
        kinds(&spec::read(&without_actions)),
        vec![Kind::MissingSection]
    );
}

#[test]
fn an_indented_header_gets_one_diagnostic() {
    for (indent, kind) in [
        ("  ", Kind::MissingHeader),
        ("   ", Kind::OddIndentation),
        ("    ", Kind::IndentationJump),
        ("\t", Kind::TabInIndentation),
    ] {
        let reading = spec::read(&format!("{indent}{COMPLETE}"));
        assert_eq!(kinds(&reading), [kind]);
        assert!(reading.concept.is_none());
    }
}

#[test]
fn a_malformed_header_does_not_hide_state_syntax_errors() {
    let source = COMPLETE
        .replace("concept Publishing", "concept publishing")
        .replace("a Title", "???")
        .replace("a set of Items with", "a set of People with");
    let reading = spec::read(&source);
    assert_eq!(
        kinds(&reading),
        [Kind::MalformedHeader, Kind::UnrecognizedLine]
    );
    assert!(reading.concept.is_none());
    assert!(reading.schema.is_none());
}
