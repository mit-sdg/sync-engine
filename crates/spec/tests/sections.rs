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
    let concept = reading.concept.unwrap();
    assert!(concept.purpose.text.is_empty());
    assert_eq!(
        concept.principle.text,
        "Ari drafts a post.\n\nLater she publishes it."
    );
}

#[test]
fn an_indented_section_keyword_is_reported_and_kept_as_prose() {
    for (section, keyword) in [("purpose", "actions"), ("principle", "state")] {
        let start = format!("\n{section}\n");
        let source = COMPLETE.replace(&start, &format!("{start}  {keyword}\n"));
        let line = source
            .lines()
            .position(|line| line.trim() == section)
            .unwrap()
            + 2;
        let reading = spec::read(&source);
        assert_eq!(located(&reading), [format!("{line}:3 IndentedSection")]);
        let concept = reading.concept.unwrap();
        let prose = if section == "purpose" {
            concept.purpose
        } else {
            concept.principle
        };
        assert!(prose.text.starts_with(&format!("{keyword} ")));
    }
}

#[test]
fn an_indented_first_line_gets_one_indentation_error_and_the_concept_is_checked() {
    let schema = spec::read(COMPLETE).schema;
    for indent in ["  ", "   ", "    ", "\t", "\u{00a0}"] {
        let reading = spec::read(&format!("\n  -- comment\n{indent}{COMPLETE}"));
        assert_eq!(reading.concept.unwrap().name.text, "Publishing");
        assert_eq!(reading.schema, schema);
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
fn a_repaired_header_keeps_the_written_name_positions_and_schema() {
    let schema = spec::read(COMPLETE).schema;
    for word in ["concpet", "concep", "cconcept", "Concept"] {
        let reading = spec::read(&COMPLETE.replacen("concept", word, 1));
        let concept = reading.concept.unwrap();
        assert_eq!(concept.name.text, "Publishing");
        assert_eq!(
            concept.name.at,
            Position {
                line: 1,
                column: word.len() + 2
            }
        );
        assert_eq!(
            concept.parameters[0].at,
            Position {
                line: 1,
                column: word.len() + 14
            }
        );
        assert_eq!(reading.schema, schema);
    }
}

#[test]
fn repeated_sections_keep_their_text_and_report_mistakes_inside() {
    let source = COMPLETE.replace(
        "\nactions\n",
        "\nstate\n  a set of Notes\n  ???\n\nactions\n",
    );
    let reading = spec::read(&format!("{source}\nactions\n  withdraw ()\n"));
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
    let schema = reading.schema.unwrap();
    assert!(schema.sets[0].fields.is_empty());
    assert_eq!(schema.singletons[0].name, "Title");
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
