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
    assert_eq!(
        located(&reading),
        ["13:9 UnexpectedIndent", "16:9 UnexpectedIndent"]
    );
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
    let (state, diagnostics) = read_state(&[
        "a set of Reactions with",
        "  a Person",
        "  a Target",
        "  a Kind is Like or Laugh",
        "  a Time",
        "  unique person and target",
        "  unique person, target, and kind",
        "  unique person, target and time",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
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
fn lines_under_rules_are_discarded() {
    for (lines, text, expected) in [
        (
            &["Rule: first", "  Rule: discarded", "  a Title"][..],
            "first",
            "11:5 UnexpectedIndent",
        ),
        (
            &[
                "a set of Items with",
                "  Rule: This is",
                "    a Person",
                "    a Title",
            ],
            "This is",
            "12:7 UnexpectedIndent",
        ),
        (
            &[
                "a set of Items with",
                "  Rule: First,",
                "    a Person",
                "    a Title",
            ],
            "First,",
            "12:7 UnexpectedIndent",
        ),
    ] {
        let (schema, diagnostics) = common::check(lines);
        assert_eq!(diagnostics, [expected], "{lines:?}");
        assert_eq!(schema.rules, [text]);
        assert!(schema.singletons.is_empty());
        assert!(schema.sets[0].fields.is_empty());
    }
}

#[test]
fn recovery_suppresses_only_follow_on_diagnostics() {
    for (state, expected) in [
        (
            &[
                "a set of Items with",
                "  a Title !",
                "a set of Tags with",
                "  a sett of Tags",
            ][..],
            &["11:5 UnrecognizedLine", "13:5 UnrecognizedLine"][..],
        ),
        (
            &["a set of Notes with", "  a Title", "   a Body"],
            &["12:1 OddIndentation"],
        ),
        (
            &[
                "a set of Notes with",
                "  a Title",
                "  unique title",
                "    a Slug",
                "  unique slug",
            ],
            &["13:7 UnexpectedIndent"],
        ),
        (
            &[
                "a set of Notes with",
                "  a Title",
                "a set of Notes with",
                "  a Slug",
                "a set of Pinned Notes with",
                "  unique slug",
            ],
            &["12:12 DuplicateDeclaration"],
        ),
        (
            &[
                "a set of Items with",
                "  a Status is Draft, Published",
                "a set of Reviews with",
                "  a Draft Item",
                "a Draft Item is Published",
            ],
            &["11:5 UnrecognizedLine"],
        ),
        (
            &[
                "a set of Items with",
                "  a Status is",
                "    Draft, Published",
                "a set of Reviews with",
                "  a Draft Item",
                "a Draft Item is Published",
            ],
            &["11:5 UnrecognizedLine"],
        ),
        (
            &["a set of Notes with", "  a Title !", "  unique title"],
            &["11:5 UnrecognizedLine"],
        ),
        (
            &[
                "a set of Notes with",
                "  a Title !",
                "  unique title and missing",
            ],
            &["11:5 UnrecognizedLine", "12:22 UnknownUniqueField"],
        ),
        (
            &[
                "a set of Notes with",
                "  a set of Tags with",
                "    a Status is Draft, Published",
                "    a Absent !",
                "  a Absent",
                "a set of Ready Absent",
                "a Absent is Published",
                "a Unknown Note is Published",
                "a Draft Note is Unknown",
            ],
            &[
                "12:7 UnrecognizedLine",
                "13:7 UnrecognizedLine",
                "17:5 UnknownContainmentSubject",
                "18:19 UnknownContainmentTarget",
            ],
        ),
    ] {
        let reading = spec::read(&with_state(state));
        assert_eq!(located(&reading), expected, "{state:?}");
        if expected == ["12:1 OddIndentation"] {
            let schema = reading.schema.unwrap();
            assert_eq!(schema.value_types, ["Title", "Body"]);
        }
    }
}

#[test]
fn failed_wrapped_classifications_keep_the_joined_text() {
    let (state, diagnostics) = read_state(&[
        "a Stage is",
        "  Draft, Published",
        "a set of Items with",
        "  a Status is",
        "    Draft,",
        "    Published",
    ]);
    assert_eq!(
        diagnostics,
        ["10:3 UnrecognizedLine", "13:5 UnrecognizedLine"]
    );
    let [TopLevel::Unrecognized(top), TopLevel::Declaration(items)] = state.as_slice() else {
        panic!("expected the unrecognized line and a declaration");
    };
    let [Member::Unrecognized(member)] = items.members.as_slice() else {
        panic!("expected one unrecognized member");
    };
    assert_eq!(top.text, "a Stage is Draft, Published");
    assert_eq!(member.text, "a Status is Draft, Published");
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
    let reading = spec::read(&with_state(&[
        "a set of Flags wiht",
        "  a Title !",
        "a set of Open Flags",
        "a set of Notes with",
        "  a title text",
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
            "14:5 UnrecognizedLine",
            "15:7 UnrecognizedLine",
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
    assert_eq!(flags.text, "a set of Flags wiht");
    assert_eq!(
        flags.at,
        Position {
            line: 10,
            column: 3
        }
    );
    assert_eq!(field.text, "a title text");
    assert_eq!(
        field.at,
        Position {
            line: 14,
            column: 5
        }
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets.len(), 1);
    assert!(schema.subsets[0].uniques.is_empty());
    assert!(schema.subsets[0].fields.is_empty());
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

#[test]
fn keyword_hints_allow_lowercase_typos_and_wrong_case() {
    let generic = "Write a field such as `a Title`, a `unique` line, or a `Rule:` line.";
    for (line, hint) in [
        ("  a Seat wth", generic),
        ("  a Width !", generic),
        ("  a width number", generic),
        ("  a Width With !", generic),
        (
            "  a set of Tags (Tag) wiht",
            "Did you mean `with` instead of `wiht`?",
        ),
        (
            "  a set of Tags (Tag) With",
            "Did you mean `with` instead of `With`?",
        ),
    ] {
        let reading = spec::read(&with_state(&["a set of Notes with", line]));
        assert_eq!(located(&reading), ["11:5 UnrecognizedLine"], "{line}");
        assert_eq!(reading.diagnostics[0].hint.as_deref(), Some(hint), "{line}");
    }
}
