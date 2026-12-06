//! Lines, indentation, and comments.

mod common;

use common::{read_state, with_state};
use spec::Kind;
use spec::written::{Member, TopLevel};

#[test]
fn a_tab_in_indentation_is_reported_once() {
    let source = with_state(&["a set of Items with", "  a Title"])
        .replace("  a set of Items with", "\ta set of Items with");
    let reading = spec::read(&source);
    let kinds: Vec<Kind> = reading
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.kind)
        .collect();
    assert_eq!(kinds, vec![Kind::TabInIndentation]);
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
