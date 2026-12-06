//! Plain subsets, singleton subsets, and stages.

mod common;

use common::{check, located, with_state};
use spec::read;
use spec::schema::{SingletonCount, SubsetKind};
use spec::written::Collection;

#[test]
fn subsets_use_the_set_name_or_member_type_according_to_the_count() {
    let (schema, diagnostics) = check(&[
        "a seq of Pinned Items",
        "a set of Shared Folders",
        "a Root Folder",
        "an optional Featured Item",
        "a set of Folders",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(schema.subsets[0].set, "Items");
    assert_eq!(
        schema.subsets[0].kind,
        SubsetKind::Plain {
            collection: Collection::Seq
        }
    );
    assert_eq!(
        schema.subsets[1].kind,
        SubsetKind::Plain {
            collection: Collection::Set
        }
    );
    assert_eq!(schema.subsets[2].set, "Folders");
    assert_eq!(
        schema.subsets[2].kind,
        SubsetKind::Singleton {
            count: SingletonCount::Exactly
        }
    );
    assert_eq!(
        schema.subsets[3].kind,
        SubsetKind::Singleton {
            count: SingletonCount::AtMost
        }
    );
}

#[test]
fn a_subset_requires_a_known_parent_set_in_the_right_form() {
    let (schema, diagnostics) = check(&[
        "a set of Pinned Item",
        "a Featured Items",
        "a set of Ready Reports",
    ]);
    assert_eq!(
        diagnostics,
        [
            "10:19 UnknownSubsetSet",
            "11:14 UnknownSubsetSet",
            "12:18 UnknownSubsetSet"
        ]
    );
    assert!(schema.subsets.is_empty());
}

#[test]
fn a_subset_takes_one_qualifier() {
    let (schema, diagnostics) = check(&["a set of Trusted Verified Items"]);
    assert_eq!(diagnostics, ["10:3 SubsetWordCount"]);
    assert!(schema.subsets.is_empty());
}

#[test]
fn a_subset_can_only_be_declared_once_even_with_a_different_count() {
    let (schema, diagnostics) = check(&[
        "a set of Pinned Items",
        "a seq of Pinned Items",
        "an optional Pinned Item",
        "a set of Notes",
        "a set of Pinned Notes",
    ]);
    assert_eq!(
        diagnostics,
        ["11:12 DuplicateSubset", "12:15 DuplicateSubset"]
    );
    assert_eq!(schema.subsets.len(), 2);
    assert_eq!(schema.subsets[0].set, "Items");
    assert_eq!(schema.subsets[1].set, "Notes");
}

#[test]
fn a_rejected_set_does_not_also_report_unknown_subset_or_member_references() {
    let (schema, diagnostics) = check(&[
        "a set of People",
        "a set of Verified People",
        "an optional Verified People",
        "a set of Teams with",
        "  a person People",
        "  a verified Verified People",
        "  a set of People",
        "  a set of Verified People (Person)",
    ]);
    assert_eq!(diagnostics, ["10:12 MissingSetSingular"]);
    assert!(schema.subsets.is_empty());
    assert!(schema.sets[0].fields.is_empty());
}

#[test]
fn a_subset_uses_its_parent_sets_member_type_without_an_explicit_singular() {
    let state = [
        "a set of Items with",
        "  a Status is Draft or Published",
        "a set of Published Items (Other) with",
        "  a publishedAt Time",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(located(&reading), ["12:29 SubsetSingular"]);
    let (schema, diagnostics) = check(&[
        state[0],
        state[1],
        "a set of Published Items with",
        state[3],
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(reading.schema.unwrap(), schema);
    assert_eq!(schema.subsets[0].fields[0].name, "publishedAt");
}

#[test]
fn subsets_with_the_same_written_words_can_have_different_parents() {
    let (schema, diagnostics) = check(&[
        "a set of People (Person)",
        "a set of Accounts (People)",
        "a set of Verified People",
        "an optional Verified People",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    let sets: Vec<_> = schema
        .subsets
        .iter()
        .map(|subset| subset.set.as_str())
        .collect();
    assert_eq!(sets, ["People", "Accounts"]);
}

#[test]
fn a_repeated_subset_still_checks_its_singular() {
    let (schema, diagnostics) = check(&[
        "a set of Published Items",
        "a set of Published Items (Item)",
    ]);
    assert_eq!(
        diagnostics,
        ["11:12 DuplicateSubset", "11:29 SubsetSingular"]
    );
    assert_eq!(schema.subsets.len(), 1);
}
