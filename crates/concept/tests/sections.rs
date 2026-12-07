//! The header and the sections.

mod common;

use common::located;
use concept::Position;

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
    let reading = concept::read(COMPLETE);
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
    assert_eq!(concept.actions[0].name.text, "publish");
    assert_eq!(concept.actions[0].prose[0].text, "requires a draft");

    let reading =
        concept::read(&COMPLETE.replace("concept Publishing [Item]", "concept Publishing"));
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
    let reading = concept::read(source);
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
fn parsed_lines_drop_comments_and_behavior_prose_keeps_double_hyphens() {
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
  published () : many (Item) -- a query
  -- after the last query
";
    let reading = concept::read(source);
    assert_eq!(located(&reading), Vec::<String>::new());
    let concept = reading.concept.expect("a concept");
    assert_eq!(concept.name.at, Position { line: 2, column: 9 });
    assert_eq!(
        concept.actions[0].prose[0].text,
        "requires a draft -- a condition"
    );
    assert_eq!(
        concept.actions[0].name.at,
        Position {
            line: 15,
            column: 3
        }
    );
    let queries = concept.queries.expect("queries");
    assert_eq!(queries[0].name.text, "published");
    assert_eq!(
        queries[0].name.at,
        Position {
            line: 21,
            column: 3
        }
    );
}

#[test]
fn a_run_of_lines_before_the_first_section_is_reported_once() {
    let reading = concept::read(&COMPLETE.replace("\npurpose\n", "\n"));
    let concept = reading.concept.unwrap();
    assert!(concept.purpose.text.is_empty());
    assert_eq!(
        concept.principle.text,
        "Ari drafts a post.\n\nLater she publishes it."
    );
}

#[test]
fn an_indented_section_keyword_still_starts_a_checked_section() {
    let source = COMPLETE
        .replace("\nstate\n", "\n  state\n")
        .replace("a Title", "a Phantom Thing");
    let reading = concept::read(&source);
    assert_eq!(
        located(&reading),
        ["12:3 IndentedSection", "14:5 UnknownSubsetMember"]
    );
    let concept = reading.concept.unwrap();
    assert_eq!(
        concept.principle.text,
        "Ari drafts a post.\n\nLater she publishes it."
    );
    assert_eq!(concept.state.len(), 1);
}

#[test]
fn repaired_purpose_headings_keep_their_body() {
    for heading in ["purpse", "purpose Lets users do things."] {
        let reading = concept::read(&COMPLETE.replace("\npurpose\n", &format!("\n{heading}\n")));
        assert_eq!(located(&reading), ["3:1 UnknownSection"]);
        assert_eq!(
            reading.concept.unwrap().purpose.text,
            "Let an item be prepared in private, made public, and later withdrawn."
        );
    }
}

#[test]
fn a_near_miss_state_heading_keeps_its_own_body() {
    let source = COMPLETE.replace("\nactions\n", "\nstates\n  a set of Notes\n\nactions\n");
    let reading = concept::read(&source);
    assert_eq!(located(&reading), ["16:1 UnknownSection"]);
    assert_eq!(reading.schema.unwrap().sets[1].name, "Notes");
}

#[test]
fn an_indented_first_line_gets_one_indentation_error_and_the_concept_is_checked() {
    let schema = concept::read(COMPLETE).schema;
    for indent in ["  ", "   ", "    ", "\t", "\u{00a0}"] {
        let reading = concept::read(&format!("\n  -- comment\n{indent}{COMPLETE}"));
        assert_eq!(reading.concept.unwrap().name.text, "Publishing");
        assert_eq!(reading.schema, schema);
    }
}

#[test]
fn a_leading_byte_order_mark_does_not_change_the_header_or_its_columns() {
    let reading = concept::read(&format!("\u{feff}{COMPLETE}"));
    assert_eq!(located(&reading), Vec::<String>::new());
    let name = reading.concept.unwrap().name;
    assert_eq!(name.text, "Publishing");
    assert_eq!(name.at, Position { line: 1, column: 9 });
    assert_eq!(reading.schema.unwrap().concept, "Publishing");
}

#[test]
fn a_repaired_header_keeps_the_written_name_positions_and_schema() {
    let schema = concept::read(COMPLETE).schema;
    for word in ["concpet", "concep", "cconcept", "Concept"] {
        let reading = concept::read(&COMPLETE.replacen("concept", word, 1));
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
    let reading = concept::read(&format!("{source}\nactions\n  withdraw ()\n"));
    let concept = reading.concept.unwrap();
    assert_eq!(concept.state.len(), 3);
    assert_eq!(concept.actions[0].name.text, "publish");
    assert_eq!(concept.actions[0].prose[0].text, "requires a draft");
    assert_eq!(concept.actions[1].name.text, "withdraw");
    assert_eq!(reading.schema.unwrap().sets[1].name, "Notes");
}

#[test]
fn no_state_block_crosses_a_heading() {
    let reading = concept::read(&COMPLETE.replace("    a Title", "state\n    a Title"));
    let schema = reading.schema.unwrap();
    assert!(schema.sets[0].fields.is_empty());
    assert_eq!(schema.singletons[0].name, "Title");
}

#[test]
fn actions_and_queries_use_the_same_indentation_unit_as_state() {
    for unit in ["  ", "    "] {
        let source = format!(
            "concept Test\npurpose\nprinciple\nstate\n{unit}a set of Items\nactions\n{unit}run ()\n{unit}{unit}Note (for reviewers): nothing is stored.\nqueries\n{unit}find () : (Item)\n{unit}{unit}filter\n"
        );
        let reading = concept::read(&source);
        assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
        let concept = reading.concept.unwrap();
        assert_eq!(
            concept.actions[0].prose[0].text,
            "Note (for reviewers): nothing is stored."
        );
        let query = &concept.queries.as_ref().unwrap()[0];
        assert_eq!(query.prose[0].text, "filter");
        assert_eq!(query.prose[0].at.column, 2 * unit.len() + 1);
    }
}

#[test]
fn comments_between_signatures_keep_their_physical_line() {
    for indent in ["", "  "] {
        let source = format!(
            "concept Example\npurpose\nprinciple\nstate\nactions\n  send ()\n{indent}-- action\n  cancel ()\nqueries\n  find () : (Item)\n{indent}-- query\n  count () : (Number)\n"
        );
        let reading = concept::read(&source);
        assert!(reading.diagnostics.is_empty());
        let concept = reading.concept.unwrap();
        let queries = concept.queries.unwrap();
        assert_eq!(concept.actions[0].name.at.line, 6);
        assert_eq!(concept.actions[1].name.at.line, 8);
        assert_eq!(queries[0].name.at.line, 10);
        assert_eq!(queries[1].name.at.line, 12);
    }
}

#[test]
fn present_but_empty_behavior_sections_are_allowed() {
    let source = format!(
        "{}\nactions\n  -- to be written\n\nqueries\n",
        COMPLETE.split("\nactions\n").next().unwrap()
    );
    let reading = concept::read(&source);
    assert_eq!(located(&reading), Vec::<String>::new());
    let concept = reading.concept.unwrap();
    let queries = concept.queries.unwrap();
    assert!(concept.actions.is_empty());
    assert!(queries.is_empty());
}
