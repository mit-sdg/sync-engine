//! Each SSF line form.

mod common;

use common::{
    FIRST_STATE_LINE, classification, declarations, fields, kinds, read_state, texts, with_state,
};
use spec::written::{Collection, Count, FieldKind, Member, TopLevel};
use spec::{Kind, Position};

#[test]
fn a_declaration_is_a_count_and_a_name() {
    let (state, kinds) = read_state(&[
        "a set of Items with",
        "  a Title",
        "a seq of Reviews with",
        "  a Rating",
        "an optional Featured Item",
        "a Limits with",
        "  a sessionLifetime Duration",
        "a set of Categories (Category) with",
        "  a unique Name",
    ]);
    assert_eq!(kinds, vec![]);
    let declarations = declarations(&state);
    let counts: Vec<Count> = declarations
        .iter()
        .map(|declaration| declaration.count)
        .collect();
    assert_eq!(
        counts,
        vec![
            Count::Set,
            Count::Seq,
            Count::Optional,
            Count::One,
            Count::Set
        ]
    );
    assert_eq!(texts(&declarations[2].words), vec!["Featured", "Item"]);
    assert_eq!(
        declarations[4]
            .singular
            .as_ref()
            .map(|name| name.text.as_str()),
        Some("Category")
    );
}

#[test]
fn a_field_names_its_type_and_may_name_itself() {
    let (state, kinds) = read_state(&[
        "a set of Accounts with",
        "  a Title",
        "  a publishedAt Time",
        "  an optional unique Phone",
        "  a sponsor Verified User",
        "a set of Users",
        "a set of Verified Users",
    ]);
    assert_eq!(kinds, vec![]);
    let fields = fields(declarations(&state)[0]);
    assert!(fields[0].name.is_none());
    assert_eq!(
        fields[1].name.as_ref().map(|name| name.text.as_str()),
        Some("publishedAt")
    );
    assert!(fields[2].optional && fields[2].unique);
    assert_eq!(
        fields[3].name.as_ref().map(|name| name.text.as_str()),
        Some("sponsor")
    );
    let FieldKind::Value { words } = &fields[3].kind else {
        panic!("expected a value field")
    };
    assert_eq!(texts(words), vec!["Verified", "User"]);
}

#[test]
fn a_collection_field_is_a_set_or_seq_and_may_have_fields() {
    let (state, kinds) = read_state(&[
        "a set of Wholes with",
        "  a set of Tags",
        "  an items seq of Item",
        "  a set of Parts with",
        "    an Amount",
    ]);
    assert_eq!(kinds, vec![]);
    let fields = fields(declarations(&state)[0]);
    let collections: Vec<Collection> = fields
        .iter()
        .filter_map(|field| match &field.kind {
            FieldKind::Collection { collection, .. } => Some(*collection),
            _ => None,
        })
        .collect();
    assert_eq!(
        collections,
        vec![Collection::Set, Collection::Seq, Collection::Set]
    );
    assert!(fields[2].with);
    assert_eq!(fields[2].members.len(), 1);
}

#[test]
fn a_classification_lists_its_values() {
    let (state, kinds) = read_state(&[
        "a set of Items with",
        "  a Status is Draft, Published, or Archived",
        "a set of Shares with",
        "  a Kind is Direct or Group",
        "a set of Reports with",
        "  an optional workflow Outcome is Upheld or Dismissed",
    ]);
    assert_eq!(kinds, vec![]);
    let declarations = declarations(&state);
    assert_eq!(
        texts(classification(declarations[0]).1),
        vec!["Draft", "Published", "Archived"]
    );
    assert_eq!(
        texts(classification(declarations[1]).1),
        vec!["Direct", "Group"]
    );
    let (outcome, _) = classification(declarations[2]);
    assert!(outcome.optional);
    assert_eq!(
        outcome.name.as_ref().map(|name| name.text.as_str()),
        Some("workflow")
    );
}

#[test]
fn a_classification_can_wrap_after_is_or_a_comma() {
    let (state, kinds) = read_state(&[
        "a set of Submissions with",
        "  a Stage is",
        "    Draft, Submitted, InReview,",
        "    Returned, or Accepted",
    ]);
    assert_eq!(kinds, vec![]);
    let (_, values) = classification(declarations(&state)[0]);
    assert_eq!(
        texts(values),
        vec!["Draft", "Submitted", "InReview", "Returned", "Accepted"]
    );
}

#[test]
fn comments_do_not_interrupt_a_wrapped_classification() {
    let (state, kinds) = read_state(&[
        "a set of Items with -- a declaration",
        "  a Status is -- a field",
        "         -- a comment at an odd indentation",
        "    Draft, -- a value",
        "-- a comment at declaration depth",
        "    or Published -- another value",
    ]);
    assert!(kinds.is_empty());
    let (_, values) = classification(declarations(&state)[0]);
    assert_eq!(texts(values), ["Draft", "Published"]);
    assert_eq!(
        values[1].at,
        Position {
            line: FIRST_STATE_LINE + 5,
            column: 10,
        }
    );
}

#[test]
fn each_classification_continuation_reports_only_its_first_nested_line() {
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
    assert_eq!(kinds(&reading), [Kind::UnexpectedIndent; 2]);
    assert_eq!(reading.diagnostics[0].at.line, FIRST_STATE_LINE + 3);
    assert_eq!(reading.diagnostics[1].at.line, FIRST_STATE_LINE + 6);
    let concept = reading.concept.unwrap();
    let declarations = declarations(&concept.state);
    assert_eq!(
        texts(classification(declarations[0]).1),
        ["Draft", "Pending", "Released"]
    );
    assert_eq!(declarations[0].members.len(), 2);
}

#[test]
fn a_unique_line_lists_fields() {
    let (state, kinds) = read_state(&[
        "a set of Reactions with",
        "  a Person",
        "  a Target",
        "  a Kind is Like or Laugh",
        "  a Time",
        "  unique person and target",
        "  unique person, target, and kind",
        "  unique person, target and time",
    ]);
    assert_eq!(kinds, vec![]);
    let lists: Vec<Vec<&str>> = declarations(&state)[0]
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Unique(unique) => Some(texts(&unique.fields)),
            _ => None,
        })
        .collect();
    assert_eq!(lists[0], vec!["person", "target"]);
    assert_eq!(lists[1], vec!["person", "target", "kind"]);
    assert_eq!(lists[2], vec!["person", "target", "time"]);
}

#[test]
fn containment_and_rule_lines_sit_at_the_top_level() {
    let (state, kinds) = read_state(&[
        "a set of Trusted Users",
        "a Trusted User is Verified",
        "Rule: a list holds at most 100 items",
        "a set of Users",
        "a set of Verified Users",
    ]);
    assert_eq!(kinds, vec![]);
    let TopLevel::Containment(containment) = &state[1] else {
        panic!("expected containment")
    };
    assert_eq!(texts(&containment.subject), vec!["Trusted", "User"]);
    assert_eq!(containment.target.text, "Verified");
    let TopLevel::Rule(rule) = &state[2] else {
        panic!("expected a rule line")
    };
    assert_eq!(rule.text, "a list holds at most 100 items");
}

#[test]
fn top_level_and_block_rules_keep_double_hyphens() {
    let (state, kinds) = read_state(&[
        "Rule:   a score is 0--100   ",
        "a set of Items with",
        "  Rule:   -- a rule can start with double hyphens   ",
    ]);
    assert!(kinds.is_empty());
    let [TopLevel::Rule(top), TopLevel::Declaration(items)] = state.as_slice() else {
        panic!("expected a top-level rule and a declaration");
    };
    let [Member::Rule(member)] = items.members.as_slice() else {
        panic!("expected a rule inside the declaration");
    };
    assert_eq!(top.text, "a score is 0--100");
    assert_eq!(member.text, "-- a rule can start with double hyphens");
}

#[test]
fn names_may_be_in_any_cased_script() {
    let (_, kinds) = read_state(&[
        "a set of Kitablar (Kitab) with",
        "  a Başlıq",
        "  a müəllif Müəllif",
    ]);
    assert_eq!(kinds, vec![]);
}

#[test]
fn a_block_needs_with_and_with_needs_a_block() {
    let (_, kinds) = read_state(&["a set of Items", "  a Title"]);
    assert_eq!(kinds, vec![Kind::MissingWith]);
    let (_, kinds) = read_state(&["a set of Items with"]);
    assert_eq!(kinds, vec![Kind::EmptyWith]);
}

#[test]
fn nothing_is_indented_under_a_field_without_a_block_or_a_rule() {
    for line in [
        "a Title",
        "a seq of Tags",
        "a Kind is Direct or Group",
        "Rule: This is",
        "Rule: First,",
    ] {
        let (state, found) = read_state(&[
            "a set of Items with",
            &format!("  {line}"),
            "    a Person",
            "    a Title",
        ]);
        assert_eq!(found, [Kind::UnexpectedIndent], "{line}");
        if let Some(text) = line.strip_prefix("Rule: ") {
            let [Member::Rule(rule)] = declarations(&state)[0].members.as_slice() else {
                panic!("expected one rule");
            };
            assert_eq!(rule.text, text);
        }
    }
}

#[test]
fn a_near_miss_keyword_gets_a_suggestion() {
    let reading = spec::read(&with_state(&["a set of Items wiht", "  a Title"]));
    let hint = reading.diagnostics[0].hint.clone().unwrap_or_default();
    assert_eq!(reading.diagnostics[0].kind, Kind::UnrecognizedLine);
    assert!(hint.contains("`with`"), "hint was: {hint}");

    let reading = spec::read(&with_state(&["a set of Items with", "  a sett of Tags"]));
    let hint = reading.diagnostics[0].hint.clone().unwrap_or_default();
    assert!(hint.contains("`set`"), "hint was: {hint}");
}

#[test]
fn a_classification_at_the_top_level_says_where_it_goes() {
    let reading = spec::read(&with_state(&["a Status is Draft, Published, or Archived"]));
    let hint = reading.diagnostics[0].hint.clone().unwrap_or_default();
    assert!(hint.contains("inside a set"), "hint was: {hint}");
}

#[test]
fn two_unrelated_mistakes_give_two_messages() {
    let reading = spec::read(&with_state(&[
        "a set of Items with",
        "  a Title !",
        "a set of Tags with",
        "  a sett of Tags",
    ]));
    let lines: Vec<usize> = reading
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.at.line)
        .collect();
    assert_eq!(lines, vec![FIRST_STATE_LINE + 1, FIRST_STATE_LINE + 3]);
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
