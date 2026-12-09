//! Uniqueness lines and modifiers.

mod common;

use common::{check, with_state};
use concept::read;
use concept::schema::Type;

#[test]
fn unique_modifiers_are_recorded_before_unique_lines() {
    let (schema, diagnostics) = check(&[
        "a set of Votes with",
        "  unique item and voter",
        "  an Item",
        "  a unique Voter",
        "  a Kind that is Approval or Objection",
        "  unique item, voter, and kind",
        "  a Time",
        "  unique item, voter and time",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    let uniques = &schema.sets[0].uniques;
    assert_eq!(uniques.len(), 4);
    assert_eq!(uniques[0].fields, ["voter"]);
    assert_eq!(uniques[1].fields, ["item", "voter"]);
    assert_eq!(uniques[2].fields, ["item", "voter", "kind"]);
    assert_eq!(uniques[3].fields, ["item", "voter", "time"]);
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
        "a set of Users with",
        "  an Email",
        "  a Status that is Active or Inactive",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert!(schema.sets[0].uniques.is_empty());
    assert_eq!(schema.subsets[0].qualifier, "Verified");
    assert_eq!(schema.subsets[0].uniques[0].fields, ["email", "verifiedOn"]);
    assert_eq!(schema.subsets[1].qualifier, "Active");
    assert_eq!(schema.subsets[1].uniques[0].fields, ["email", "team"]);
}

#[test]
fn singleton_subset_blocks_reject_uniqueness_but_keep_fields() {
    for subset in ["a Featured User with", "an optional Featured User with"] {
        let (schema, diagnostics) = check(&[
            "a set of Users with",
            "  an Email",
            subset,
            "  a unique Code",
            "  unique email",
        ]);
        assert_eq!(
            diagnostics,
            ["13:5 UniqueSingletonField", "14:5 UniqueSingletonLine"]
        );
        assert_eq!(schema.subsets[0].fields[0].name, "code");
        assert!(schema.subsets[0].uniques.is_empty());
    }
}

#[test]
fn a_unique_line_can_name_a_field_whose_type_failed() {
    let (_, diagnostics) = check(&[
        "a set of Notes with",
        "  a Title",
        "  a Verifed User",
        "  unique verifedUser and title",
        "a set of Users",
    ]);
    assert_eq!(diagnostics, ["12:5 UnknownSubsetMember"]);
}

#[test]
fn unique_lines_report_out_of_scope_names_at_their_positions() {
    let state = [
        "a set of Users with",
        "  a Name",
        "  a Status that is Active or Inactive",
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
    let (schema, _) = check(&[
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
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].uniques.len(), 1);
    assert_eq!(schema.sets[0].uniques[0].fields, ["title"]);
    assert!(schema.subsets[0].uniques.is_empty());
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
    assert_eq!(diagnostics, Vec::<String>::new());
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
fn a_unique_modifier_can_apply_to_optional_and_classification_fields() {
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  an optional unique Code",
        "  a unique State that is Draft or Published",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(schema.sets[0].uniques[0].fields, ["code"]);
    assert_eq!(schema.sets[0].uniques[1].fields, ["state"]);
    assert!(schema.sets[0].fields[0].optional);
}

#[test]
fn repeated_unique_fields_and_constraints_are_kept_once() {
    for (lines, kept) in [
        (
            &["  unique item and item", "  an Item"][..],
            vec![&["item"][..]],
        ),
        (
            &[
                "  unique name and email",
                "  a Name",
                "  an Email",
                "  unique email and name",
            ],
            vec![&["name", "email"]],
        ),
        (
            &[
                "  unique name and email",
                "  a Name",
                "  an Email",
                "  unique name",
            ],
            vec![&["name", "email"], &["name"]],
        ),
        (&["  a unique Email", "  unique email"], vec![&["email"]]),
        (&["  unique email", "  a unique Email"], vec![&["email"]]),
    ] {
        let mut state = vec!["a set of Users with"];
        state.extend_from_slice(lines);
        let (schema, _) = check(&state);
        let uniques: Vec<_> = schema.sets[0]
            .uniques
            .iter()
            .map(|unique| unique.fields.as_slice())
            .collect();
        assert_eq!(uniques, kept, "{lines:?}");
    }
}

#[test]
fn a_derived_field_name_is_normalized_after_lowercasing() {
    let (schema, diagnostics) = check(&["a set of Notes with", "  a J̌", "  unique ǰ"]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(schema.sets[0].fields[0].name, "ǰ");
    assert_eq!(schema.sets[0].uniques[0].fields, ["ǰ"]);
}

#[test]
fn keyword_field_names_can_be_referenced_by_unique_lines() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a Set",
        "  a Title",
        "  a Andover",
        "  unique set, title, and andover",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(
        schema.sets[0].uniques[0].fields,
        ["set", "title", "andover"]
    );
}
