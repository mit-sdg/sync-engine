//! Name recovery follows the declaration and its scope, not the words on a damaged line.

mod common;

use common::{check, located, with_state};

#[test]
fn name_recovery_reports_only_independent_errors() {
    for (case, lines, expected) in [
        (
            "a field type does not declare a field of the same name",
            &["a set of Notes with", "  a label Text !", "  unique text"][..],
            &["11:5 UnrecognizedLine", "12:12 UnknownUniqueField"][..],
        ),
        (
            "a failed Draft stage belongs to Notes only",
            &[
                "a set of Notes with",
                "  a Status is Draft or Published Archived",
                "a set of Users",
                "a set of Published Users",
                "a set of Reports with",
                "  a Draft Note",
                "  a Draft User",
                "a Draft Note is Published",
                "a Draft User is Published",
                "a Published User is Draft",
            ],
            &[
                "11:5 UnrecognizedLine",
                "16:5 UnknownSubsetMember",
                "18:5 UnknownContainmentSubject",
                "19:23 UnknownContainmentTarget",
            ],
        ),
        (
            "a lowercase set name is repaired on the declaration",
            &[
                "a set of flags with",
                "  a Tag",
                "a set of Open Flags",
                "a set of Notices with",
                "  an Open Flag",
            ],
            &["10:3 UnrecognizedLine"],
        ),
        (
            "a damaged set propagates through its subset to member references",
            &[
                "a set of Flags wiht",
                "  a Tag",
                "a set of Open Flags",
                "a set of Notices with",
                "  an Open Flag",
                "  a set of Open Flags",
            ],
            &["10:3 UnrecognizedLine"],
        ),
        (
            "a subset rejected for an unknown base accounts for its own name",
            &[
                "a set of Open Flags",
                "an optional Open Ghost",
                "a set of Notes with",
                "  a set of Open Flags",
                "  an Open Ghost",
                "  a Closed Ghost",
            ],
            &[
                "10:17 UnknownSubsetSet",
                "11:20 UnknownSubsetSet",
                "15:5 UnknownSubsetMember",
            ],
        ),
        (
            "failed field readings are local even when sets share a spelling",
            &[
                "a set of Notes with",
                "  a Label is Draft or Published Archived",
                "  unique label",
                "a set of Users with",
                "  unique label",
            ],
            &["11:5 UnrecognizedLine", "14:12 UnknownUniqueField"],
        ),
    ] {
        let reading = spec::read(&with_state(lines));
        assert_eq!(located(&reading), expected, "{case}");
    }
}

#[test]
fn a_set_with_no_singular_keeps_its_block_and_reports_independent_errors() {
    let (schema, diagnostics) = check(&[
        "a set of People with",
        "  a Name",
        "  a contact Unknown Item",
        "  unique contact",
        "  unique missing",
    ]);
    assert_eq!(
        diagnostics,
        [
            "10:12 MissingSetSingular",
            "12:5 UnknownSubsetMember",
            "14:12 UnknownUniqueField",
        ],
    );
    assert_eq!(schema.sets[0].member, None);
    assert_eq!(schema.sets[0].fields[0].name, "name");
}

#[test]
fn a_missing_parent_singular_explains_only_fields_the_parent_could_supply() {
    let (schema, diagnostics) = check(&[
        "a set of People with",
        "  an Email",
        "a set of Dogs with",
        "  a Breed",
        "an optional Featured Person with",
        "  unique email",
        "  unique breed",
        "  unique missing",
    ]);
    assert_eq!(
        diagnostics,
        [
            "10:12 MissingSetSingular",
            "16:12 UnknownUniqueField",
            "17:12 UnknownUniqueField",
        ]
    );
    assert_eq!(schema.sets[0].member, None);
    assert!(schema.subsets.is_empty());
}

#[test]
fn a_reserved_set_name_fails_only_the_bindings_that_were_rejected() {
    let reading = spec::read(
        &with_state(&[
            "a set of Signs (Marker)",
            "a set of Markers (Flag)",
            "a set of Open Markers",
            "a set of Notes with",
            "  an Open Flag",
            "  a set of Open Markers",
            "  an Open Marker",
        ])
        .replace("[Item]", "[Marker]"),
    );
    assert_eq!(
        located(&reading),
        ["11:12 ParameterSetName", "16:5 UnknownSubsetMember"]
    );
    let schema = reading.schema.unwrap();
    assert!(schema.subsets.is_empty());
    assert!(schema.sets[1].fields.is_empty());
}

#[test]
fn a_rejected_set_explains_a_subset_field_and_its_uniqueness_line() {
    let source = with_state(&[
        "a set of Signs (Flag)",
        "a set of Flags (Badge)",
        "a set of Open Flags",
        "a set of Notes with",
        "  an elected Open Badge",
        "  unique elected",
        "  unique other",
    ])
    .replace("[Item]", "[Flag]");
    let reading = spec::read(&source);
    assert_eq!(
        located(&reading),
        ["11:12 ParameterSetName", "16:12 UnknownUniqueField"]
    );
    let schema = reading.schema.unwrap();
    assert!(schema.subsets.is_empty());
    assert!(schema.sets[1].fields.is_empty());
}

#[test]
fn a_broken_classification_still_links_ready_items_to_active_items() {
    let (schema, diagnostics) = check(&[
        "a set of Items",
        "a set of Active Items with",
        "  a Tag",
        "  a Phase is Ready or Waiting Done",
        "a set of Ready Items with",
        "  unique tag",
        "  a Phase",
    ]);
    assert_eq!(diagnostics, ["13:5 UnrecognizedLine"]);
    assert!(schema.classifications.is_empty());
    assert_eq!(schema.subsets[1].qualifier, "Ready");
    assert_eq!(schema.subsets[1].uniques[0].fields, ["tag"]);
    assert!(schema.subsets[1].fields.is_empty());
}

#[test]
fn a_classification_in_a_collection_whose_type_failed_does_not_escape() {
    let (schema, diagnostics) = check(&[
        "a set of Notes with",
        "  a set of Produce with",
        "    a Shape is Round or Square",
        "    a bad Missing Type",
        "    unique shape and bad",
        "  a Shape",
        "  unique shape",
    ]);
    assert_eq!(
        diagnostics,
        ["11:5 MissingCollectionSingular", "13:7 UnknownSubsetMember"]
    );
    assert!(schema.classifications.is_empty());
    assert!(schema.sets[0].fields.is_empty());
    assert!(schema.sets[0].uniques.is_empty());
}
