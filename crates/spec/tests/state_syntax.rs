//! State syntax recovery and source positions.

mod common;

use common::{
    FIRST_STATE_LINE, classification, declarations, kinds, read_state, texts, with_state,
};
use spec::written::Member;
use spec::{Kind, Position};

#[test]
fn complete_rule_lines_ending_in_is_or_a_comma_do_not_wrap() {
    for rule_text in ["This is", "First,"] {
        let (state, found) = read_state(&[
            "a set of Items with",
            &format!("  Rule: {rule_text}"),
            "    a Person",
        ]);
        assert_eq!(found, [Kind::UnexpectedIndent]);
        let [Member::Rule(rule)] = declarations(&state)[0].members.as_slice() else {
            panic!("expected one rule");
        };
        assert_eq!(rule.text, rule_text);
    }
}

#[test]
fn classification_continuations_keep_each_names_source_position() {
    let (state, found) = read_state(&[
        "a set of Items with",
        "  a Status is Préparé,",
        "    Re\u{301}vise\u{301}, or Approved",
    ]);
    assert_eq!(found, []);
    let (_, values) = classification(declarations(&state)[0]);
    assert_eq!(texts(values), ["Préparé", "Révisé", "Approved"]);
    assert_eq!(
        values[0].at,
        Position {
            line: FIRST_STATE_LINE + 1,
            column: 17
        }
    );
    assert_eq!(
        values[1].at,
        Position {
            line: FIRST_STATE_LINE + 2,
            column: 7
        }
    );
    assert_eq!(
        values[2].at,
        Position {
            line: FIRST_STATE_LINE + 2,
            column: 20
        }
    );
}

#[test]
fn nothing_is_indented_under_a_classification_continuation() {
    let reading = spec::read(&with_state(&[
        "a set of Items with",
        "  a Status is",
        "    Draft,",
        "      first unexpected line",
        "      second unexpected line",
        "    Pending, or Released",
        "      third unexpected line",
        "  a Title",
    ]));
    assert_eq!(kinds(&reading), [Kind::UnexpectedIndent; 3]);
    assert_eq!(reading.diagnostics[0].at.line, FIRST_STATE_LINE + 3);
    assert_eq!(reading.diagnostics[1].at.line, FIRST_STATE_LINE + 4);
    assert_eq!(reading.diagnostics[2].at.line, FIRST_STATE_LINE + 6);
    let concept = reading.concept.unwrap();
    let declarations = declarations(&concept.state);
    assert_eq!(
        texts(classification(declarations[0]).1),
        ["Draft", "Pending", "Released"]
    );
    assert_eq!(declarations[0].members.len(), 2);
}

#[test]
fn nothing_is_indented_under_a_value_field() {
    let (_, found) = read_state(&["a set of Items with", "  a Title", "    a Person"]);
    assert_eq!(found, [Kind::UnexpectedIndent]);
}

#[test]
fn nothing_is_indented_under_a_seq_field_without_with() {
    let (_, found) = read_state(&["a set of Items with", "  a seq of Tags", "    a Person"]);
    assert_eq!(found, [Kind::UnexpectedIndent]);
}

#[test]
fn optional_precedes_unique_and_each_modifier_appears_at_most_once() {
    for modifiers in [
        "unique optional",
        "optional optional",
        "unique unique",
        "optional unique optional",
    ] {
        for field in ["Email", "set of Tags", "Status is Draft or Published"] {
            let source = with_state(&["a set of Items with", &format!("  a {modifiers} {field}")]);
            let reading = spec::read(&source);
            assert_eq!(kinds(&reading), [Kind::UnrecognizedLine], "{source}");
            assert_eq!(
                reading.diagnostics[0].hint.as_deref(),
                Some("Write `optional` before `unique`, each at most once.")
            );
        }
    }

    let (state, found) = read_state(&[
        "a set of Items with",
        "  an optional unique Status is Draft or Published",
    ]);
    assert_eq!(found, []);
    let (field, _) = classification(declarations(&state)[0]);
    assert!(field.optional && field.unique);
}

#[test]
fn a_classification_list_needs_a_final_or() {
    for list in ["Draft, Published", "Draft, Pending, Published"] {
        let (_, found) = read_state(&["a set of Items with", &format!("  a Status is {list}")]);
        assert_eq!(found, [Kind::UnrecognizedLine], "{list}");
    }
    let (state, found) = read_state(&[
        "a set of Items with",
        "  a Status is Draft, Pending or Published",
    ]);
    assert_eq!(found, []);
    assert_eq!(
        texts(classification(declarations(&state)[0]).1),
        ["Draft", "Pending", "Published"]
    );
}

#[test]
fn a_unique_field_list_needs_a_final_and() {
    for list in ["item, voter", "item, voter, kind"] {
        let (_, found) = read_state(&[
            "a set of Votes with",
            "  an Item",
            "  a Voter",
            "  a Kind",
            &format!("  unique {list}"),
        ]);
        assert_eq!(found, [Kind::UnrecognizedLine], "{list}");
    }
}

#[test]
fn names_normalize_to_nfc_and_columns_follow_the_original_text() {
    let reading = spec::read(&with_state(&[
        "a set of Items with",
        "  a cafe\u{301} Label",
        "  unique café and voter",
        "  unique cafe\u{301} and missing",
        "  Rule: cafe\u{301}",
        "  a Voter",
    ]));
    assert_eq!(kinds(&reading), [Kind::UnknownUniqueField]);
    assert_eq!(
        reading.diagnostics[0].at,
        Position {
            line: FIRST_STATE_LINE + 3,
            column: 22
        }
    );
    let concept = reading.concept.unwrap();
    let declarations = declarations(&concept.state);
    let [Member::Field(field), _, _, Member::Rule(rule), _] = declarations[0].members.as_slice()
    else {
        panic!("expected the field, unique lines and rule");
    };
    assert_eq!(field.name.as_ref().unwrap().text, "café");
    assert_eq!(rule.text, "cafe\u{301}");
}
