//! Lines, indentation, and comments.

mod common;

use common::{read_state, reindent, with_state};
use concept::written::{Member, TopLevel};

#[test]
fn fixtures_read_the_same_with_each_indent_unit() {
    for source in [
        include_str!("../../../fixtures/concepts/examples/Posting.concept"),
        include_str!("../../../fixtures/concepts/examples/Sessioning.concept"),
    ] {
        let canonical = concept::read(source);
        assert!(canonical.diagnostics.is_empty());
        let schema = canonical.schema.unwrap();
        for unit in [" ", "   ", "    ", "        ", "\t"] {
            let reading = concept::read(&reindent(source, unit));
            assert!(
                reading.diagnostics.is_empty(),
                "{unit:?}: {:?}",
                reading.diagnostics
            );
            assert_eq!(reading.schema.as_ref(), Some(&schema), "{unit:?}");
        }
    }
}

#[test]
fn misaligned_fields_and_classification_continuations_keep_their_schema() {
    let canonical = with_state(&[
        "a set of Items with",
        "  a Title",
        "  a Status that is Draft",
        "    or Published",
    ]);
    let schema = concept::read(&canonical).schema.unwrap();
    for unit in ["  ", "   ", "    ", "        ", "\t"] {
        let source = reindent(&canonical, unit);
        let wrap = source.replace(
            &format!("{}or Published", unit.repeat(3)),
            &format!("{}or Published", unit.repeat(4)),
        );
        let field = source.replace(
            &format!("\n{}a Title", unit.repeat(2)),
            &format!("\n{unit} a Title"),
        );
        for changed in [wrap, field] {
            assert_eq!(
                concept::read(&changed).schema.as_ref(),
                Some(&schema),
                "{unit:?}"
            );
        }
    }
}

#[test]
fn prose_and_comments_do_not_set_the_indent_unit() {
    let source = with_state(&["a set of Notes with", "  a Title"])
        .replace("  Exists for tests.", "\t Exists for tests.")
        .replace(
            "\nstate\n",
            "\nstate\n        -- before the first declaration\n",
        );
    let reading = concept::read(&source);
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    assert_eq!(reading.schema.unwrap().sets[0].fields.len(), 1);
}

#[test]
fn invalid_first_indents_and_left_margin_openers_keep_their_children() {
    let canonical = with_state(&["a set of Items with", "  a Title", "a set of Logs"]);
    let schema = concept::read(&canonical).schema.unwrap();
    for unit in [" ", "   ", "    ", "        ", "\t"] {
        let source = reindent(&canonical, unit);
        for (indent, kind) in [
            ("\u{a0}", "IndentationCharacter"),
            (" \t", "MixedIndentation"),
            ("", "IndentedTooLittle"),
        ] {
            let source = source.replace(
                &format!("\n{unit}a set of Items"),
                &format!("\n{indent}a set of Items"),
            );
            let reading = concept::read(&source);
            assert_eq!(
                reading.schema.as_ref(),
                Some(&schema),
                "{unit:?} to {indent:?}"
            );
            assert_eq!(
                common::located(&reading),
                [format!("10:1 {kind}")],
                "{unit:?} to {indent:?}"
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
fn indentation_errors_keep_the_established_unit() {
    let canonical = with_state(&["a set of Notes"]);
    for (unit, wrong, kind) in [
        ("   ", "\t", "MixedIndentation"),
        ("   ", "    ", "OddIndentation"),
        ("   ", "         ", "IndentedTooFar"),
        ("\t", " ", "MixedIndentation"),
        ("\t", "\t ", "MixedIndentation"),
        ("\t", "\t\t\t", "IndentedTooFar"),
        ("\t", "\u{a0}", "IndentationCharacter"),
    ] {
        let source = reindent(&canonical, unit).replace(
            &format!("{unit}act ()"),
            &format!("{wrong}act ()\n{unit}other ()"),
        );
        assert_eq!(
            common::located(&concept::read(&source)),
            [format!("13:1 {kind}")],
            "{wrong:?}"
        );
    }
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
    let (state, _) = read_state(&["\u{a0}a set of Notes", "???", "a set of Logs"]);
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
