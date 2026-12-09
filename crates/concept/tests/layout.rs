//! Lines, indentation, and comments.

mod common;

use common::{read_state, with_state};
use concept::written::{Member, TopLevel};

#[test]
fn the_first_indented_line_sets_the_width_for_every_section() {
    let canonical = with_state(&[
        "a set of Items with",
        "  a Title",
        "  a Status that is Draft",
        "    or Published",
    ]);
    let schema = concept::read(&canonical).schema;
    let wide = canonical
        .lines()
        .map(|line| {
            format!(
                "{}{}",
                " ".repeat(line.len() - line.trim_start().len()),
                line
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let reading = concept::read(&wide);
    assert!(reading.diagnostics.is_empty());
    assert_eq!(reading.schema, schema);
    let reading =
        concept::read(&wide.replace("            or Published", "                or Published"));
    assert_eq!(reading.schema, schema);
    let reading = concept::read(&wide.replace("        a Title", "      a Title"));
    assert_eq!(reading.schema, schema);
    for (source, indent) in [(&canonical, "  "), (&wide, "    ")] {
        for invalid in [" ", "   ", "     ", "      ", "\t"] {
            let source = source.replace(&format!("{indent}a set"), &format!("{invalid}a set"));
            assert_eq!(
                concept::read(&source).schema,
                schema,
                "{indent:?} to {invalid:?}"
            );
        }
    }
}

#[test]
fn text_outside_a_section_does_not_establish_the_indent_width() {
    let source = with_state(&["a set of Notes with", "  a Title"]);
    let schema = concept::read(&source).schema;
    for (before, after, diagnostic) in [
        (
            "\npurpose\n",
            "\n    stray\n\tignored\npurpose\n",
            "3:5 LineOutsideSection",
        ),
        (
            "\nstate\n",
            "\nappendix\n    skipped\n\tignored\nstate\n",
            "9:1 UnknownSection",
        ),
    ] {
        let reading = concept::read(&source.replace(before, after));
        assert_eq!(common::located(&reading), [diagnostic]);
        assert_eq!(reading.schema, schema);
    }
}

#[test]
fn only_the_first_bad_indent_is_reported_as_the_width() {
    let source =
        with_state(&[" a set of Notes", " a set of Logs"]).replace("  act ()", "   act ()");
    assert_eq!(
        common::located(&concept::read(&source)),
        [
            "10:1 IndentationUnit",
            "11:1 OddIndentation",
            "14:1 OddIndentation"
        ]
    );
}

#[test]
fn layout_errors_take_priority_over_line_repairs_and_checker_warnings() {
    let reading = concept::read(&with_state(&[
        "a set of Notes with",
        "   a uniqe Name",
        "   a Body !",
    ]));
    assert_eq!(reading.schema.unwrap().sets[0].fields.len(), 2);
}

#[test]
fn comments_and_blank_lines_do_not_end_a_block() {
    let (state, diagnostics) = read_state(&[
        "a set of Items with",
        "  a Title -- the item's title",
        "",
        "  -- a whole-line comment",
        "  a Body",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    let TopLevel::Declaration(items) = &state[0] else {
        panic!("expected a declaration")
    };
    assert_eq!(items.members.len(), 2);
    assert!(
        items
            .members
            .iter()
            .all(|member| matches!(member, Member::Field(_)))
    );
}

#[test]
fn a_stray_quote_does_not_hide_a_comment_in_ssf() {
    let reference = concept::read(&with_state(&[r#"a set of Items ""#]));
    let reading = concept::read(&with_state(&[r#"a set of Items " -- comment"#]));
    assert_eq!(common::located(&reading), ["10:3 UnrecognizedLine"]);
    assert_eq!(reading.diagnostics, reference.diagnostics);
    assert_eq!(reading.schema, reference.schema);
}

#[test]
fn an_invalid_first_indent_keeps_later_state_lines() {
    let (state, _) = read_state(&["    a set of Notes", "???", "a set of Logs"]);
    let [
        TopLevel::Declaration(notes),
        TopLevel::Unrecognized(line),
        TopLevel::Declaration(logs),
    ] = state.as_slice()
    else {
        panic!("expected both declarations and the unrecognized line");
    };
    assert_eq!(notes.words[0].text, "Notes");
    assert_eq!(line.text.text, "???");
    assert_eq!(logs.words[0].text, "Logs");
}
