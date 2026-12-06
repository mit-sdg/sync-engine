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
fn subset_errors_keep_only_distinct_subsets_of_known_parents() {
    for (lines, expected, kept) in [
        (
            &[
                "a set of Pinned Item",
                "a Featured Items",
                "a set of Ready Reports",
            ][..],
            &[
                "10:19 UnknownSubsetSet",
                "11:14 UnknownSubsetSet",
                "12:18 UnknownSubsetSet",
            ][..],
            &[][..],
        ),
        (
            &["a set of Trusted Verified Items"],
            &["10:3 SubsetWordCount"],
            &[],
        ),
        (
            &[
                "a set of Pinned Items",
                "a seq of Pinned Items",
                "an optional Pinned Item",
                "a set of Notes",
                "a set of Pinned Notes",
            ],
            &["11:12 DuplicateSubset", "12:15 DuplicateSubset"],
            &[("Pinned", "Items"), ("Pinned", "Notes")],
        ),
        (
            &[
                "a set of Published Items",
                "a set of Published Items (Item)",
            ],
            &["11:29 SubsetSingular"],
            &[("Published", "Items")],
        ),
    ] {
        let (schema, diagnostics) = check(lines);
        assert_eq!(diagnostics, expected, "{lines:?}");
        assert_eq!(
            schema
                .subsets
                .iter()
                .map(|subset| (subset.qualifier.as_str(), subset.set.as_str()))
                .collect::<Vec<_>>(),
            kept
        );
    }
}

#[test]
fn a_set_with_no_singular_keeps_its_set_name_without_binding_a_member_type() {
    let (schema, diagnostics) = check(&[
        "a set of People",
        "a set of Verified People",
        "a set of Verified Folks",
        "an optional Verified Person",
        "a set of Teams with",
        "  a title People",
        "  a person Person",
        "  a verified Verified Person",
        "  a set of People",
        "  a set of Verified People (Person)",
    ]);
    assert_eq!(
        diagnostics,
        [
            "10:12 MissingSetSingular",
            "12:21 UnknownSubsetSet",
            "13:24 UnknownSubsetSet",
            "17:5 UnknownSubsetMember"
        ]
    );
    assert_eq!(schema.subsets.len(), 1);
    assert_eq!(schema.subsets[0].set, "People");
    assert_eq!(schema.subsets[0].qualifier, "Verified");
    assert_eq!(
        common::field_types(&schema.sets[1].fields),
        [
            ("title", spec::schema::Type::Value("People".into())),
            ("person", spec::schema::Type::Value("Person".into())),
        ]
    );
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
