//! Each SSF line form.

mod common;

use common::{
    FIRST_STATE_LINE, classification, declarations, fields, located, read_state, texts, with_state,
};
use spec::Position;
use spec::written::{Collection, Count, FieldKind, Member, TopLevel};

#[test]
fn a_declaration_is_a_count_and_a_name() {
    let (state, diagnostics) = read_state(&[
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
    assert_eq!(diagnostics, Vec::<String>::new());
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
    let (state, diagnostics) = read_state(&[
        "a set of Accounts with",
        "  a Title",
        "  a publishedAt Time",
        "  an optional unique Phone",
        "  a sponsor Verified User",
        "a set of Users",
        "a set of Verified Users",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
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
    let (state, diagnostics) = read_state(&[
        "a set of Wholes with",
        "  a set of Tags",
        "  an items seq of Item",
        "  a set of Parts with",
        "    an Amount",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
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
    let (state, diagnostics) = read_state(&[
        "a set of Items with",
        "  a Status is Draft, Published or Archived",
        "a set of Shares with",
        "  a Kind is Direct or Group",
        "a set of Reports with",
        "  an optional unique workflow Outcome is Upheld or Dismissed",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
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
    assert!(outcome.optional && outcome.unique);
    assert_eq!(
        outcome.name.as_ref().map(|name| name.text.as_str()),
        Some("workflow")
    );
}

#[test]
fn a_classification_can_wrap_at_word_boundaries() {
    for (lines, expected) in [
        (
            &[
                "  a Stage is",
                "    Draft, Submitted, InReview,",
                "    Returned, or Accepted",
            ][..],
            &["Draft", "Submitted", "InReview", "Returned", "Accepted"][..],
        ),
        (
            &["  a Status is Draft, Published", "    or Archived"],
            &["Draft", "Published", "Archived"],
        ),
        (
            &["  a Status is Draft, Published, or", "    Archived"],
            &["Draft", "Published", "Archived"],
        ),
    ] {
        let mut state = vec!["a set of Submissions with"];
        state.extend_from_slice(lines);
        let (state, diagnostics) = read_state(&state);
        assert!(diagnostics.is_empty(), "{lines:?}");
        assert_eq!(texts(classification(declarations(&state)[0]).1), expected);
    }
}

#[test]
fn comments_do_not_interrupt_a_wrapped_classification() {
    let (state, diagnostics) = read_state(&[
        "a set of Items with -- a declaration",
        "  a Status is -- a field",
        "         -- a comment at an odd indentation",
        "    Draft, -- a value",
        "-- a comment at declaration depth",
        "    or Published -- another value",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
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
fn a_wrap_does_not_absorb_standalone_fields_or_unique_lines() {
    let (schema, diagnostics) = common::check(&[
        "a set of Notes with",
        "  a Status is",
        "    Draft or Published",
        "    a Title",
        "    unique title",
    ]);
    assert_eq!(diagnostics, ["13:1 IndentedTooFar"]);
    assert_eq!(schema.sets[0].fields.len(), 2);
    assert_eq!(schema.sets[0].uniques[0].fields, ["title"]);
}

#[test]
fn wraps_leave_independent_unrecognized_lines_for_the_state_reader() {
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
    assert_eq!(
        located(&reading),
        [
            "13:9 UnrecognizedLine",
            "14:9 UnrecognizedLine",
            "16:9 UnrecognizedLine"
        ]
    );
    let concept = reading.concept.unwrap();
    let declarations = declarations(&concept.state);
    assert_eq!(
        texts(classification(declarations[0]).1),
        ["Draft", "Pending", "Released"]
    );
    assert_eq!(declarations[0].members.len(), 5);
}

#[test]
fn containment_and_rule_lines_sit_at_the_top_level() {
    let (state, diagnostics) = read_state(&[
        "a set of Trusted Users",
        "a Trusted User is Verified",
        "Rule: a list holds at most 100 items",
        "a set of Users",
        "a set of Verified Users",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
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
    let (state, diagnostics) = read_state(&[
        "Rule:   a score is 0--100   ",
        "a set of Items with",
        "  Rule:   -- a rule can start with double hyphens   ",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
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
fn lines_under_rules_are_moved_to_the_rules_depth() {
    for (lines, rules, expected) in [
        (
            &["Rule: first", "  Rule: second", "  a Title"][..],
            &["first", "second"][..],
            "11:1 IndentedTooFar",
        ),
        (
            &[
                "a set of Items with",
                "  Rule: This is",
                "    a Person",
                "    a Title",
            ],
            &["This is"],
            "12:1 IndentedTooFar",
        ),
        (
            &[
                "a set of Items with",
                "  Rule: First,",
                "    a Person",
                "    a Title",
            ],
            &["First,"],
            "12:1 IndentedTooFar",
        ),
    ] {
        let (schema, diagnostics) = common::check(lines);
        assert_eq!(diagnostics, [expected], "{lines:?}");
        assert_eq!(schema.rules, rules);
        if rules.len() == 2 {
            assert_eq!(schema.singletons[0].name, "Title");
        } else {
            let fields: Vec<_> = schema.sets[0]
                .fields
                .iter()
                .map(|field| field.name.as_str())
                .collect();
            assert_eq!(fields, ["person", "title"]);
        }
    }
}

#[test]
fn discarded_text_does_not_bind_names_in_the_checker() {
    // Flagged Notes has no repair, so neither its stages nor the
    // declarations in its nested block bind anything.
    let (schema, diagnostics) = common::check(&[
        "a set of Notes",
        "a set of Flagged Notes ! ? with",
        "  a Status is Draft or Published",
        "  a set of Tags with",
        "    a Visibility is Visible or Hidden",
        "a set of Reports with",
        "  a Draft Note",
        "  a Hidden Note",
        "  a Missing Note",
        "a Draft Note is Published",
        // The previous sentence keeps its first error (the missing subject).
        "a Known Note is Published",
        "a set of Known Notes",
    ]);
    assert_eq!(
        diagnostics,
        [
            "11:3 UnrecognizedLine",
            "16:5 UnknownSubsetMember",
            "17:5 UnknownSubsetMember",
            "18:5 UnknownSubsetMember",
            "19:5 UnknownContainmentSubject",
            "20:19 UnknownContainmentTarget",
        ]
    );
    assert!(schema.sets[1].fields.is_empty());
}

#[test]
fn a_failed_wrap_keeps_each_physical_line() {
    let (state, diagnostics) = read_state(&[
        "a set of Items with",
        "  a Status is",
        "    Draft,",
        "    ! ? Published",
    ]);
    assert_eq!(
        diagnostics,
        [
            "11:5 UnrecognizedLine",
            "12:7 UnrecognizedLine",
            "13:7 UnrecognizedLine",
        ]
    );
    let members = &declarations(&state)[0].members;
    assert!(
        matches!(&members[0], Member::Field(field) if matches!(field.kind, FieldKind::Value { .. }))
    );
    let texts: Vec<_> = members[1..]
        .iter()
        .map(|member| match member {
            Member::Unrecognized(line) => line.text.text.as_str(),
            _ => panic!("expected a separate unrecognized line"),
        })
        .collect();
    assert_eq!(texts, ["Draft,", "! ? Published"]);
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
    assert_eq!(located(&reading), ["13:22 UnknownUniqueField"]);
    let concept = reading.concept.unwrap();
    let declarations = declarations(&concept.state);
    let [Member::Field(field), _, _, Member::Rule(rule), _] = declarations[0].members.as_slice()
    else {
        panic!("expected the field, unique lines and rule");
    };
    assert_eq!(field.name.as_ref().unwrap().text, "café");
    assert_eq!(rule.text, "cafe\u{301}");
}

#[test]
fn unrecognized_lines_are_kept_and_their_blocks_are_read_for_syntax() {
    // Neither opener has a repair. Keep their blocks and syntax
    // errors, but bind no names from the openers or their children.
    let reading = spec::read(&with_state(&[
        "a set of Flags ! ? with",
        "  a Title !",
        "a set of Open Flags",
        "a set of Notes with",
        "  a title set of text ! ? with",
        "    a Hidden !",
        "    a Body",
        "  unique title",
        "a set of New Notes with",
        "  unique title and hidden",
        "  a Hidden",
        "  a Ready Flag",
        "a Ready Flag is Hidden",
    ]));
    assert_eq!(
        located(&reading),
        [
            "10:3 UnrecognizedLine",
            "11:5 UnrecognizedLine",
            "12:17 UnknownSubsetSet",
            "14:5 UnrecognizedLine",
            "15:7 UnrecognizedLine",
            "17:12 UnknownUniqueField",
            "19:12 UnknownUniqueField",
            "21:5 UnknownSubsetMember",
            "22:11 UnknownContainmentMember",
        ]
    );
    let concept = reading.concept.unwrap();
    let [
        TopLevel::Unrecognized(flags),
        _,
        TopLevel::Declaration(notes),
        _,
        TopLevel::Containment(_),
    ] = concept.state.as_slice()
    else {
        panic!("expected an unrecognized line, three declarations, and a containment");
    };
    let [Member::Unrecognized(field), Member::Unique(_)] = notes.members.as_slice() else {
        panic!("expected the unrecognized field and the unique line");
    };
    assert_eq!(flags.text.text, "a set of Flags ! ? with");
    assert_eq!(flags.members.len(), 1);
    assert_eq!(
        flags.text.at,
        Position {
            line: 10,
            column: 3
        }
    );
    assert_eq!(field.text.text, "a title set of text ! ? with");
    assert_eq!(field.members.len(), 2);
    assert_eq!(
        field.text.at,
        Position {
            line: 14,
            column: 5
        }
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets.len(), 1);
    assert!(schema.subsets[0].uniques.is_empty());
    assert_eq!(schema.subsets[0].fields.len(), 1);
    assert_eq!(schema.subsets[0].fields[0].name, "hidden");
    assert!(schema.sets[0].fields.is_empty());
    assert!(schema.containments.is_empty());
}

#[test]
fn keyword_prefixes_and_decimal_digits_are_allowed_in_names() {
    let fields = [
        ("  an android Device", "android"),
        ("  an order Number", "order"),
        ("  an island Name", "island"),
        ("  a score٢ Score٢", "score٢"),
        ("  a settings Config", "settings"),
        ("  a sequence Number", "sequence"),
        ("  an offset Number", "offset"),
        ("  a without Exception", "without"),
        ("  a uniqueness Number", "uniqueness"),
        ("  an optionality Number", "optionality"),
        ("  a snake_case Snake_Case", "snake_case"),
        ("  a with_suffix Number", "with_suffix"),
    ];
    let mut lines = vec!["a set of Notes with"];
    lines.extend(fields.map(|(line, _)| line));
    let (schema, diagnostics) = common::check(&lines);
    assert!(diagnostics.is_empty());
    let kept: Vec<_> = schema.sets[0]
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect();
    assert_eq!(kept, fields.map(|(_, name)| name));
}

fn read_repair(lines: &[&str], diagnostic: &str, hint: &str) -> spec::Reading {
    let reading = spec::read(&with_state(lines));
    assert_eq!(located(&reading), [diagnostic], "{lines:?}");
    assert_eq!(reading.diagnostics[0].hint.as_deref(), Some(hint));
    reading
}

#[test]
fn removing_a_word_keeps_the_field_available_to_unique() {
    for line in ["  a Reporter !", "  a ! Reporter"] {
        let reading = read_repair(
            &["a set of Flags with", line, "  unique reporter"],
            "11:5 UnrecognizedLine",
            "Remove `!`.",
        );
        let concept = reading.concept.unwrap();
        let field = fields(declarations(&concept.state)[0])[0];
        let FieldKind::Value { words } = &field.kind else {
            panic!("expected a value field");
        };
        assert_eq!(texts(words), ["Reporter"]);
        assert_eq!(
            words[0].at,
            Position {
                line: 11,
                column: line.find("Reporter").unwrap() + 3
            }
        );
        assert_eq!(reading.schema.unwrap().sets[0].uniques.len(), 1);
    }
}

#[test]
fn disagreeing_repairs_leave_the_line_unrecognized() {
    let (state, diagnostics) = read_state(&["a set of Flags with", "  a unique optional Email"]);
    assert_eq!(diagnostics, ["11:5 UnrecognizedLine"]);
    let [Member::Unrecognized(line)] = declarations(&state)[0].members.as_slice() else {
        panic!("expected an unrecognized field");
    };
    assert_eq!(line.text.text, "a unique optional Email");
}

#[test]
fn identical_repairs_keep_the_positions_for_the_reported_edit() {
    let reading = read_repair(
        &["a a set of Flags"],
        "10:3 UnrecognizedLine",
        "Remove `a`.",
    );
    let concept = reading.concept.unwrap();
    let flags = declarations(&concept.state)[0];
    assert_eq!(texts(&flags.words), ["Flags"]);
    assert_eq!(
        flags.at,
        Position {
            line: 10,
            column: 5
        }
    );
}
