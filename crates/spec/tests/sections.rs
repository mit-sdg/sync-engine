//! The header and the sections.

mod common;

use common::located;
use spec::Position;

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
    assert_eq!(located(&reading), Vec::<String>::new());
    let concept = reading.concept.expect("a concept");
    assert_eq!(concept.name.text, "Publishing");
    let parameters: Vec<&str> = concept
        .parameters
        .iter()
        .map(|name| name.text.as_str())
        .collect();
    assert_eq!(parameters, vec!["Item"]);
    assert!(concept.queries.is_none(), "queries may be left out");
    assert_eq!(
        concept.purpose.text,
        "Let an item be prepared in private, made public, and later withdrawn."
    );
    assert_eq!(
        concept.principle.text,
        "Ari drafts a post.\n\nLater she publishes it."
    );
    assert_eq!(
        concept.actions.text,
        "publish (item: Item)\n  requires a draft"
    );

    let reading = spec::read(&COMPLETE.replace("concept Publishing [Item]", "concept Publishing"));
    assert_eq!(located(&reading), Vec::<String>::new());
    assert!(reading.concept.expect("a concept").parameters.is_empty());
}

#[test]
fn prose_keeps_indented_double_hyphens_and_does_not_set_the_indent_width() {
    let source = "\
concept Sharing

purpose
    Lets authors
      share drafts
   -- privately
-- comment before principle

principle
\tAri shares a draft.
  -- Ben reads it.
-- comment within principle

\u{a0}Ari withdraws it.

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
    assert_eq!(located(&reading), Vec::<String>::new());
    let concept = reading.concept.expect("a concept");
    assert_eq!(concept.name.at, Position { line: 2, column: 9 });
    assert_eq!(
        concept.actions.text,
        "publish (item: Item)\n  requires a draft"
    );
    assert_eq!(
        concept.actions.at,
        Position {
            line: 15,
            column: 3
        }
    );
    let queries = concept.queries.expect("queries");
    assert_eq!(queries.text, "_published ()");
    assert_eq!(
        queries.at,
        Position {
            line: 21,
            column: 3
        }
    );
}

#[test]
fn a_run_of_lines_before_the_first_section_is_reported_once() {
    let reading = spec::read(&COMPLETE.replace("\npurpose\n", "\n"));
    assert_eq!(
        located(&reading),
        ["1:1 MissingSection", "3:3 LineOutsideSection"]
    );
    let concept = reading.concept.unwrap();
    assert!(concept.purpose.text.is_empty());
    assert_eq!(
        concept.principle.text,
        "Ari drafts a post.\n\nLater she publishes it."
    );
}

#[test]
fn a_near_miss_section_suggests_the_keyword_and_reads_its_body() {
    let reading = spec::read(&COMPLETE.replace("\nstate\n", "\nState\n"));
    assert_eq!(located(&reading), ["12:1 UnknownSection"]);
    assert_eq!(
        reading.diagnostics[0].hint.as_deref(),
        Some("Did you mean `state`?")
    );
    assert_eq!(reading.schema.unwrap().sets[0].fields[0].name, "title");
}

#[test]
fn a_recovered_heading_keeps_its_first_error_even_if_out_of_order() {
    let source = "\
concept Publishing
purpose
  Let authors publish drafts.
state
  a set of Drafts
principel
  Ari publishes a draft.
actions
  publish ()
";
    let reading = spec::read(source);
    assert_eq!(located(&reading), ["6:1 UnknownSection"]);
    assert_eq!(
        reading.concept.unwrap().principle.text,
        "Ari publishes a draft."
    );
}

#[test]
fn an_unknown_section_ends_the_previous_section_and_its_body_is_skipped() {
    let source = COMPLETE.replace(
        "\nactions\n",
        "\nappendix\n  a set of Ghosts\n\t???\n\nactions\n",
    );
    let reading = spec::read(&source);
    assert_eq!(located(&reading), ["16:1 UnknownSection"]);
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
fn an_indented_first_line_gets_one_indentation_error_and_the_concept_is_checked() {
    let body = COMPLETE.replace("a Title", "a Trusted Item");
    for indent in ["  ", "   ", "    ", "\t", "\u{00a0}"] {
        let reading = spec::read(&format!("\n  -- comment\n{indent}{body}"));
        assert_eq!(
            located(&reading),
            ["3:1 IndentedFirstLine", "16:5 UnknownSubsetMember"]
        );
        let diagnostic = &reading.diagnostics[0];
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
    assert_eq!(located(&reading), Vec::<String>::new());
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
        located(&reading),
        ["1:1 MalformedHeader", "14:5 UnrecognizedLine"]
    );
    assert!(reading.concept.is_none());
    assert!(reading.schema.is_none());
}

#[test]
fn repeated_sections_keep_their_text_and_report_mistakes_inside() {
    let source = COMPLETE.replace(
        "\nactions\n",
        "\nstate\n  a set of Notes\n  ???\n\nactions\n",
    );
    let reading = spec::read(&format!("{source}\nactions\n  withdraw ()\n"));
    assert_eq!(
        located(&reading),
        [
            "16:1 DuplicateSection",
            "18:3 UnrecognizedLine",
            "24:1 DuplicateSection",
        ]
    );
    let concept = reading.concept.unwrap();
    assert_eq!(concept.state.len(), 3);
    assert_eq!(
        concept.actions.text,
        "publish (item: Item)\n  requires a draft\n\nwithdraw ()"
    );
    assert_eq!(reading.schema.unwrap().sets[1].name, "Notes");
}

#[test]
fn no_state_block_crosses_a_heading() {
    let reading = spec::read(&COMPLETE.replace("    a Title", "state\n    a Title"));
    assert_eq!(
        located(&reading),
        [
            "13:3 EmptyWith",
            "14:1 DuplicateSection",
            "15:1 IndentedTooFar"
        ]
    );
    let schema = reading.schema.unwrap();
    assert!(schema.sets[0].fields.is_empty());
    assert_eq!(schema.singletons[0].name, "Title");
}

#[test]
fn a_recovered_heading_gets_one_diagnostic_and_keeps_its_body() {
    for (source, diagnostic, sets) in [
        (
            COMPLETE.replace("\nactions\n", "\nstates\n  a set of Notes\n\nactions\n"),
            "16:1 UnknownSection",
            &["Items", "Notes"][..],
        ),
        (
            COMPLETE.replace("\npurpose\n", "\npurpose Lets users do things.\n"),
            "3:1 UnknownSection",
            &["Items"],
        ),
    ] {
        let reading = spec::read(&source);
        assert_eq!(located(&reading), [diagnostic]);
        assert_eq!(
            reading.concept.unwrap().purpose.text,
            "Let an item be prepared in private, made public, and later withdrawn."
        );
        let schema = reading.schema.unwrap();
        let found: Vec<_> = schema.sets.iter().map(|set| set.name.as_str()).collect();
        assert_eq!(found, sets);
    }
}

#[test]
fn missing_sections_do_not_hide_header_errors() {
    let reading = spec::read("concept Test [Item, Item]\nstate\n");
    assert_eq!(
        located(&reading),
        [
            "1:1 MissingSection",
            "1:1 MissingSection",
            "1:1 MissingSection",
            "1:21 DuplicateParameter",
        ]
    );
    for (diagnostic, section) in reading
        .diagnostics
        .iter()
        .zip(["purpose", "principle", "actions"])
    {
        assert!(diagnostic.message.contains(&format!("`{section}`")));
    }
}

#[test]
fn raw_sections_report_only_indentation_errors() {
    let source = "\
concept Test
purpose
principle
state
  a set of Items
actions
    ??? first
  ??? second

  -- comments and blank lines do not change depth
      ??? jumped
queries
    ??? first
  ??? second
   ??? odd
\t??? tab
";
    let reading = spec::read(source);
    assert_eq!(
        located(&reading),
        [
            "7:1 IndentedTooFar",
            "11:1 IndentedTooFar",
            "13:1 IndentedTooFar",
            "15:1 OddIndentation",
            "16:1 TabInIndentation",
        ]
    );
}

#[test]
fn raw_sections_preserve_indentation_relative_to_the_section() {
    for unit in ["  ", "    "] {
        let source = format!(
            "concept Test\npurpose\nprinciple\nstate\nactions\n{unit}run\n{unit}{unit}nested\nqueries\n{unit}find\n{unit}{unit}filter\n"
        );
        let reading = spec::read(&source);
        assert!(reading.diagnostics.is_empty());
        let concept = reading.concept.unwrap();
        assert_eq!(concept.actions.text, format!("run\n{unit}nested"));
        assert_eq!(concept.queries.unwrap().text, format!("find\n{unit}filter"));
    }
}

#[test]
fn an_empty_raw_section_uses_its_headings_position() {
    let source = format!(
        "{}\nactions\n  -- to be written\n\nqueries\n",
        COMPLETE.split("\nactions\n").next().unwrap()
    );
    let reading = spec::read(&source);
    assert_eq!(located(&reading), Vec::<String>::new());
    let concept = reading.concept.unwrap();
    let queries = concept.queries.unwrap();
    assert_eq!(concept.actions.text, "");
    assert_eq!(queries.text, "");
    assert_eq!(
        concept.actions.at,
        Position {
            line: 16,
            column: 1
        }
    );
    assert_eq!(
        queries.at,
        Position {
            line: 19,
            column: 1
        }
    );
}
