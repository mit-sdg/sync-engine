//! Uniqueness lines and modifiers.

mod common;

use common::{FIRST_STATE_LINE, check, kinds, with_state};
use spec::schema::Type;
use spec::{Kind, Position, Severity, read};

#[test]
fn unique_modifiers_are_recorded_before_unique_lines() {
    let (schema, diagnostics) = check(&[
        "a set of Votes with",
        "  unique item and voter",
        "  an Item",
        "  a unique Voter",
        "  a Kind is Approval or Objection",
        "  unique item, voter, and kind",
    ]);
    assert_eq!(diagnostics, []);
    let uniques = &schema.sets[0].uniques;
    assert_eq!(uniques.len(), 3);
    assert_eq!(uniques[0].fields, ["voter"]);
    assert_eq!(uniques[1].fields, ["item", "voter"]);
    assert_eq!(uniques[2].fields, ["item", "voter", "kind"]);
}

#[test]
fn unique_lines_in_subsets_use_local_and_set_fields() {
    let (schema, diagnostics) = check(&[
        "a set of Verified Users with",
        "  a verifiedOn Time",
        "  unique email and verifiedOn",
        "a set of Active Users with",
        "  a Team",
        "  unique email and team",
        "an optional Featured User with",
        "  unique email",
        "a set of Users with",
        "  an Email",
        "  a Status is Active or Inactive",
    ]);
    assert_eq!(diagnostics, []);
    assert!(schema.sets[0].uniques.is_empty());
    assert_eq!(schema.subsets[0].qualifier, "Verified");
    assert_eq!(schema.subsets[0].uniques[0].fields, ["email", "verifiedOn"]);
    assert_eq!(schema.subsets[1].qualifier, "Active");
    assert_eq!(schema.subsets[1].uniques[0].fields, ["email", "team"]);
    assert_eq!(schema.subsets[2].qualifier, "Featured");
    assert_eq!(schema.subsets[2].uniques[0].fields, ["email"]);
}

#[test]
fn unique_lines_report_out_of_scope_names_at_their_positions() {
    let state = [
        "a set of Users with",
        "  a Name",
        "  a Status is Active or Inactive",
        "  unique name and verifiedOn",
        "  a set of Roles with",
        "    a Label",
        "    unique label and name",
        "a set of Verified Users with",
        "  a verifiedOn Time",
        "  unique status and label",
        "a set of Active Users with",
        "  unique name and verifiedOn",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::UnknownUniqueField; 4]);
    for (diagnostic, (line, name)) in reading.diagnostics.iter().zip([
        (3, "verifiedOn"),
        (6, "name"),
        (9, "label"),
        (11, "verifiedOn"),
    ]) {
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(
            diagnostic.at,
            Position {
                line: FIRST_STATE_LINE + line,
                column: state[line].find(name).unwrap() + 3
            }
        );
    }
    let schema = reading.schema.unwrap();
    assert!(schema.sets[0].uniques.is_empty());
    assert!(
        schema
            .subsets
            .iter()
            .all(|subset| subset.uniques.is_empty())
    );
    let Type::Collection { uniques, .. } = &schema.sets[0].fields[2].ty else {
        panic!("expected a collection field")
    };
    assert!(uniques.is_empty());
}

#[test]
fn unique_lines_warn_about_optional_fields_and_keep_the_constraint() {
    let (schema, diagnostics) = check(&[
        "a set of Users with",
        "  an optional Email",
        "  a Name",
        "  unique name",
        "  unique email and name",
        "  a set of Roles with",
        "    an optional Label",
        "    unique label",
        "a set of Verified Users with",
        "  an optional Region",
        "  unique email and region",
    ]);
    assert_eq!(diagnostics, [Kind::OptionalUniqueField; 4]);
    assert_eq!(schema.sets[0].uniques[0].fields, ["name"]);
    assert_eq!(schema.sets[0].uniques[1].fields, ["email", "name"]);
    assert_eq!(schema.subsets[0].uniques[0].fields, ["email", "region"]);
    let Type::Collection { uniques, .. } = &schema.sets[0].fields[2].ty else {
        panic!("expected a collection field")
    };
    assert_eq!(uniques[0].fields, ["label"]);
}

#[test]
fn unique_lines_reject_collection_fields_in_their_scope() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a Title",
        "  a set of Tags",
        "  an items seq of Item",
        "  unique title",
        "  unique tags",
        "a set of Pinned Notes with",
        "  unique title and items",
    ]));
    assert_eq!(kinds(&reading), [Kind::UniqueCollection; 2]);
    assert_eq!(
        reading.diagnostics[0].at,
        Position {
            line: FIRST_STATE_LINE + 5,
            column: 12
        }
    );
    assert_eq!(
        reading.diagnostics[1].at,
        Position {
            line: FIRST_STATE_LINE + 7,
            column: 22
        }
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].uniques.len(), 1);
    assert_eq!(schema.sets[0].uniques[0].fields, ["title"]);
    assert!(schema.subsets[0].uniques.is_empty());
}

#[test]
fn singleton_blocks_reject_unique_lines() {
    let (_, diagnostics) = check(&[
        "a Blocklist with",
        "  a Name",
        "  unique name",
        "an optional Limits with",
        "  unique missing",
    ]);
    assert_eq!(diagnostics, [Kind::UniqueSingletonLine; 2]);
}

#[test]
fn set_fields_of_a_singleton_can_have_unique_lines() {
    let (schema, diagnostics) = check(&[
        "a Blocklist with",
        "  a set of Entries with",
        "    a Word",
        "    unique word",
        "    a set of Tags with",
        "      a Label",
        "      unique label",
    ]);
    assert_eq!(diagnostics, []);
    let Type::Collection {
        fields, uniques, ..
    } = &schema.singletons[0].fields[0].ty
    else {
        panic!("expected a collection field")
    };
    assert_eq!(uniques.len(), 1);
    assert_eq!(uniques[0].fields, ["word"]);
    let Type::Collection { uniques, .. } = &fields[1].ty else {
        panic!("expected a nested collection field")
    };
    assert_eq!(uniques[0].fields, ["label"]);
}

#[test]
fn a_unique_line_skips_an_unresolved_field_but_reports_an_independent_unknown_name() {
    let (schema, diagnostics) = check(&[
        "a set of Verified Users with",
        "  unique email",
        "  unique email and missing",
        "a set of Users with",
        "  an email Unknown Address",
        "  unique email",
    ]);
    assert_eq!(
        diagnostics,
        [Kind::UnknownUniqueField, Kind::UnknownSubsetMember]
    );
    assert!(schema.sets[0].uniques.is_empty());
    assert!(schema.subsets[0].uniques.is_empty());
}

#[test]
fn a_unique_modifier_can_apply_to_optional_and_classification_fields() {
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  an optional unique Code",
        "  a unique State is Draft or Published",
    ]);
    assert_eq!(diagnostics, []);
    assert_eq!(schema.sets[0].uniques[0].fields, ["code"]);
    assert_eq!(schema.sets[0].uniques[1].fields, ["state"]);
    assert!(schema.sets[0].fields[0].optional);
}

#[test]
fn a_unique_modifier_cannot_apply_to_a_singletons_own_fields() {
    let (_, diagnostics) = check(&[
        "a Limits with",
        "  a unique Code",
        "  a unique Mode is Low or High",
    ]);
    assert_eq!(diagnostics, [Kind::UniqueSingletonField; 2]);
}

#[test]
fn a_unique_line_keeps_a_repeated_field_once() {
    let state = ["a set of Votes with", "  unique item and item", "  an Item"];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::RepeatedUniqueField]);
    assert_eq!(
        reading.diagnostics[0].at,
        Position {
            line: FIRST_STATE_LINE + 1,
            column: state[1].rfind("item").unwrap() + 3,
        }
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].uniques.len(), 1);
    assert_eq!(schema.sets[0].uniques[0].fields, ["item"]);
}

#[test]
fn two_unique_lines_with_the_same_fields_in_different_orders_are_repeated() {
    let state = [
        "a set of Users with",
        "  unique name and email",
        "  a Name",
        "  an Email",
        "  unique email and name",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::RepeatedUnique]);
    assert_eq!(
        reading.diagnostics[0].at,
        Position {
            line: FIRST_STATE_LINE + 4,
            column: 5
        }
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].uniques.len(), 1);
    assert_eq!(schema.sets[0].uniques[0].fields, ["name", "email"]);
}

#[test]
fn a_unique_line_and_modifier_for_the_same_field_are_repeated_in_either_order() {
    for lines in [
        ["  a unique Email", "  unique email"],
        ["  unique email", "  a unique Email"],
    ] {
        let reading = read(&with_state(&["a set of Users with", lines[0], lines[1]]));
        assert_eq!(kinds(&reading), [Kind::RepeatedUnique]);
        let line = FIRST_STATE_LINE + if lines[0] == "  unique email" { 1 } else { 2 };
        assert_eq!(reading.diagnostics[0].at, Position { line, column: 5 });
        let schema = reading.schema.unwrap();
        assert_eq!(schema.sets[0].uniques.len(), 1);
        assert_eq!(schema.sets[0].uniques[0].fields, ["email"]);
    }
}

#[test]
fn a_derived_field_name_is_normalized_after_lowercasing() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  a J̌", "  unique ǰ"]);
    assert_eq!(diagnostics, []);
    assert_eq!(schema.sets[0].fields[0].name, "ǰ");
    assert_eq!(schema.sets[0].uniques[0].fields, ["ǰ"]);
}
