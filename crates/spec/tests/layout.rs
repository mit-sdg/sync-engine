//! Lines, indentation, and comments.

mod common;

use common::{located, read_state, with_state};
use spec::schema::{Declared, Type};
use spec::written::{Member, TopLevel};

#[test]
fn indentation_errors_recover_the_written_set_and_field_depths() {
    let base = with_state(&[
        "a set of Items with",
        "  a set of Tags with",
        "    a Code",
        "  a Title",
    ]);
    for (original, changed, diagnostic) in [
        (
            "  a set of Items",
            "\ta set of Items",
            "10:1 TabInIndentation",
        ),
        (
            "  a set of Items",
            "\u{a0}a set of Items",
            "10:1 TabInIndentation",
        ),
        (
            "  a set of Items",
            "\u{3000}\u{3000}a set of Items",
            "10:1 TabInIndentation",
        ),
        (
            "  a set of Items",
            "\t\u{a0}a set of Items",
            "10:1 TabInIndentation",
        ),
        (
            "    a set of Tags",
            "         a set of Tags",
            "11:1 OddIndentation",
        ),
        ("      a Code", "\t\t\ta Code", "12:1 TabInIndentation"),
        ("      a Code", "        a Code", "12:1 IndentedTooFar"),
    ] {
        let reading = spec::read(&base.replace(original, changed));
        assert_eq!(located(&reading), [diagnostic], "{changed:?}");
        let schema = reading.schema.unwrap();
        let items = &schema.sets[0];
        assert_eq!(items.name, "Items");
        assert_eq!(items.declared, Declared::Written);
        let [tags, title] = items.fields.as_slice() else {
            panic!("expected two fields on Items");
        };
        assert_eq!(tags.name, "tags");
        assert_eq!(title.name, "title");
        let Type::Collection { fields, .. } = &tags.ty else {
            panic!("expected a set field");
        };
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].name, "code");
    }
}

#[test]
fn the_first_indented_line_sets_the_width_for_every_section() {
    let canonical = with_state(&[
        "a set of Items with",
        "  a Title",
        "  a Status is Draft",
        "    or Published",
    ]);
    let schema = spec::read(&canonical).schema;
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
    let reading = spec::read(&wide);
    assert!(reading.diagnostics.is_empty());
    assert_eq!(reading.schema, schema);
    let reading =
        spec::read(&wide.replace("            or Published", "                or Published"));
    assert_eq!(located(&reading), ["13:1 IndentedTooFar"]);
    assert_eq!(reading.schema, schema);
    let reading = spec::read(&wide.replace("        a Title", "      a Title"));
    assert_eq!(located(&reading), ["11:1 OddIndentation"]);
    assert_eq!(
        reading.diagnostics[0].hint.as_deref(),
        Some("Indent with four spaces per level.")
    );
    assert_eq!(reading.schema, schema);
    for width in [1, 3, 5, 6] {
        let source = canonical.replace("  a set", &format!("{}a set", " ".repeat(width)));
        let reading = spec::read(&source);
        assert_eq!(located(&reading), ["10:1 OddIndentation"]);
        assert_eq!(reading.schema, schema);
    }
}

#[test]
fn layout_errors_take_priority_over_line_repairs_and_checker_warnings() {
    let reading = spec::read(&with_state(&[
        "a set of Notes with",
        "   a uniqe Name",
        "   a Body !",
    ]));
    assert_eq!(
        located(&reading),
        ["11:1 OddIndentation", "12:1 OddIndentation"]
    );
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
fn an_invalid_first_indent_keeps_later_state_lines() {
    let (state, diagnostics) = read_state(&["    a set of Notes", "???", "a set of Logs"]);
    assert_eq!(
        diagnostics,
        ["10:1 OddIndentation", "11:3 UnrecognizedLine"]
    );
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

#[test]
fn moving_a_block_keeps_its_following_sibling() {
    for (lines, fields) in [
        (
            &["  a set of Notes with", "  a Title", "a set of Logs"][..],
            &["title"][..],
        ),
        (
            &[
                "  a set of Notes with",
                "    a Title",
                "    a Body",
                "a set of Logs",
            ],
            &["title", "body"],
        ),
        (
            &["    a set of Notes with", "      a Title", "a set of Logs"],
            &["title"],
        ),
    ] {
        let mut state = vec!["Rule: establish two-space indentation"];
        state.extend_from_slice(lines);
        let (schema, diagnostics) = common::check(&state);
        assert_eq!(diagnostics, ["11:1 IndentedTooFar"], "{lines:?}");
        assert_eq!(
            schema.sets[0]
                .fields
                .iter()
                .map(|field| field.name.as_str())
                .collect::<Vec<_>>(),
            fields
        );
        assert_eq!(schema.sets[1].name, "Logs");
        assert!(schema.singletons.is_empty());
    }
}

#[test]
fn moving_a_set_field_preserves_its_block() {
    let jump = ["11:1 IndentedTooFar"];
    for (lines, expected, note_fields, tag_fields) in [
        (
            &[
                "a set of Notes with",
                "    a set of Tags with",
                "      a Label",
                "    a Title",
            ][..],
            &jump[..],
            &["tags"][..],
            &["label", "title"][..],
        ),
        (
            &[
                "a set of Notes with",
                "    a set of Tags with",
                "    a Title",
            ],
            &jump[..],
            &["tags"],
            &["title"],
        ),
        (
            &[
                "a set of Notes with",
                "    a set of Tags with",
                "        a Label",
                "    a Title",
            ],
            &["11:1 IndentedTooFar", "12:1 IndentedTooFar"],
            &["tags"],
            &["label", "title"],
        ),
    ] {
        let (schema, diagnostics) = common::check(lines);
        assert_eq!(diagnostics, expected, "{lines:?}");
        let fields = &schema.sets[0].fields;
        assert_eq!(
            fields
                .iter()
                .map(|field| field.name.as_str())
                .collect::<Vec<_>>(),
            note_fields
        );
        let Type::Collection { fields, .. } = &fields[0].ty else {
            panic!("expected a set field");
        };
        assert_eq!(
            fields
                .iter()
                .map(|field| field.name.as_str())
                .collect::<Vec<_>>(),
            tag_fields
        );
    }
}
