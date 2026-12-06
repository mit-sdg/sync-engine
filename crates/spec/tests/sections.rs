//! The header and the sections.

mod common;

use common::kinds;
use spec::{Kind, Position};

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
fn prose_keeps_double_hyphens_and_lines_that_start_with_them() {
    let source = "\
concept Sharing

purpose
  Lets authors share drafts -- privately

principle
  Ari shares a draft.
  -- Ben reads it.

  Ari withdraws it.

state
  a set of Drafts

actions
  share ()
";
    let reading = spec::read(source);
    assert!(reading.diagnostics.is_empty());
    let concept = reading.concept.expect("a concept");
    assert_eq!(
        concept.purpose.text,
        "Lets authors share drafts -- privately"
    );
    assert_eq!(
        concept.principle.text,
        "Ari shares a draft. -- Ben reads it.\n\nAri withdraws it."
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
fn the_header_section_keywords_actions_and_queries_drop_comments() {
    let source = "\
-- A concept
concept Publishing [Item] -- header

purpose -- prose follows
  Let authors publish drafts.

principle -- prose follows
  Ari publishes a draft.

state -- declarations follow
  a set of Items

actions -- actions follow
  -- before the first action
  publish (item: Item) -- an action
    requires a draft -- a condition
  -- after the last action

queries -- queries follow
  -- before the first query
  _published () -- a query
  -- after the last query
";
    let reading = spec::read(source);
    assert!(reading.diagnostics.is_empty());
    let concept = reading.concept.expect("a concept");
    assert_eq!(concept.name.at, Position { line: 2, column: 9 });
    assert_eq!(
        concept.actions.text,
        "publish (item: Item)\n  requires a draft"
    );
    assert_eq!(concept.queries.expect("queries").text, "_published ()");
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
fn a_run_of_lines_before_the_first_section_is_reported_once() {
    let reading = spec::read(&COMPLETE.replace("\npurpose\n", "\n"));
    assert_eq!(
        kinds(&reading),
        [Kind::MissingSection, Kind::LineOutsideSection]
    );
    assert_eq!(reading.diagnostics[1].at, Position { line: 3, column: 3 });
    let concept = reading.concept.unwrap();
    assert!(concept.purpose.text.is_empty());
    assert_eq!(
        concept.principle.text,
        "Ari drafts a post.\n\nLater she publishes it."
    );
}

#[test]
fn a_file_that_starts_with_a_misspelled_section_has_no_header() {
    let source = COMPLETE.replace("concept Publishing [Item]\n\npurpose", "purpse");
    let reading = spec::read(&source);
    assert_eq!(kinds(&reading), [Kind::UnknownSection, Kind::MissingHeader]);
    assert_eq!(
        reading.diagnostics[0].hint.as_deref(),
        Some("Did you mean `purpose`?")
    );
}

#[test]
fn a_near_miss_section_suggests_the_keyword_and_reads_its_body() {
    let reading = spec::read(&COMPLETE.replace("\nstate\n", "\nState\n"));
    assert_eq!(kinds(&reading), [Kind::UnknownSection]);
    assert_eq!(
        reading.diagnostics[0].hint.as_deref(),
        Some("Did you mean `state`?")
    );
    assert_eq!(reading.schema.unwrap().sets[0].fields[0].name, "title");
}

#[test]
fn an_unknown_section_ends_the_previous_section_and_its_body_is_skipped() {
    let source = COMPLETE.replace(
        "\nactions\n",
        "\nappendix\n  a set of Ghosts\n\t???\n\nactions\n",
    );
    let reading = spec::read(&source);
    assert_eq!(kinds(&reading), [Kind::UnknownSection]);
    let concept = reading.concept.unwrap();
    assert_eq!(concept.state.len(), 1);
    assert_eq!(
        concept.actions.text,
        "publish (item: Item)\n  requires a draft"
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets.len(), 1);
    assert_eq!(schema.sets[0].name, "Items");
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
fn an_indented_first_line_gets_one_indentation_error_and_the_concept_is_checked() {
    let body = COMPLETE.replace("a Title", "a Trusted Item");
    for indent in ["  ", "   ", "    ", "\t", "\u{00a0}"] {
        let reading = spec::read(&format!("\n  -- comment\n{indent}{body}"));
        assert_eq!(
            kinds(&reading),
            [Kind::IndentedFirstLine, Kind::UnknownSubsetMember]
        );
        let diagnostic = &reading.diagnostics[0];
        assert_eq!(diagnostic.at, Position { line: 3, column: 1 });
        assert_eq!(
            diagnostic.message,
            "The first line starts at the left margin."
        );
        assert_eq!(
            diagnostic.hint.as_deref(),
            Some("Move `concept Publishing [Item]` to the left margin.")
        );
        assert_eq!(reading.concept.unwrap().name.text, "Publishing");
        assert_eq!(reading.schema.unwrap().concept, "Publishing");
    }
}

#[test]
fn a_leading_byte_order_mark_does_not_change_the_header_or_its_columns() {
    let reading = spec::read(&format!("\u{feff}{COMPLETE}"));
    assert_eq!(kinds(&reading), []);
    let name = reading.concept.unwrap().name;
    assert_eq!(name.text, "Publishing");
    assert_eq!(name.at, Position { line: 1, column: 9 });
    assert_eq!(reading.schema.unwrap().concept, "Publishing");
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
