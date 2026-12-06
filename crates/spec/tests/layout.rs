//! Lines, indentation, and comments.

mod common;

use common::{kinds, read_state, with_state};
use spec::Kind;
use spec::written::{Member, TopLevel};

#[test]
fn a_tab_in_indentation_is_reported_once() {
    let source = with_state(&["a set of Items with", "  a Title"])
        .replace("  a set of Items with", "\ta set of Items with");
    let reading = spec::read(&source);
    assert_eq!(kinds(&reading), [Kind::TabInIndentation]);
}

#[test]
fn indentation_must_be_whole_levels_of_two_spaces() {
    let (_, kinds) = read_state(&["a set of Items with", "   a Title"]);
    assert!(kinds.contains(&Kind::OddIndentation));
}

#[test]
fn indentation_goes_one_level_at_a_time() {
    let (_, kinds) = read_state(&["a set of Items with", "      a Title"]);
    assert!(kinds.contains(&Kind::IndentationJump));
}

#[test]
fn comments_and_blank_lines_do_not_end_a_block() {
    let (state, kinds) = read_state(&[
        "a set of Items with",
        "  a Title -- the item's title",
        "",
        "  -- a whole-line comment",
        "  a Body",
    ]);
    assert_eq!(kinds, vec![]);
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
fn indentation_allows_only_ascii_spaces() {
    for indent in ["\u{00a0}\u{00a0}", "\u{3000}\u{3000}", "\t\u{00a0}"] {
        let source = with_state(&["a set of Items"])
            .replace("  a set of Items", &format!("{indent}a set of Items"));
        let reading = spec::read(&source);
        assert_eq!(kinds(&reading), [Kind::TabInIndentation], "{source}");
        assert!(
            reading
                .schema
                .unwrap()
                .sets
                .iter()
                .any(|set| set.name == "Items")
        );
    }
}

#[test]
fn a_jump_on_the_first_state_line_keeps_later_state_lines() {
    let (state, kinds) = read_state(&["  a set of Notes", "???", "a set of Logs"]);
    assert_eq!(kinds, [Kind::IndentationJump, Kind::UnrecognizedLine]);
    let [TopLevel::Declaration(notes), TopLevel::Declaration(logs)] = state.as_slice() else {
        panic!("expected both declarations");
    };
    assert_eq!(notes.words[0].text, "Notes");
    assert_eq!(logs.words[0].text, "Logs");
}
