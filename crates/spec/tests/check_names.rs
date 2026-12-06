//! Set, singleton, and parameter names in the checked schema.

mod common;

use common::{check, field_types, located, subset_member, with_state};
use spec::schema::{Declared, Owner, SingletonCount, Type};
use spec::written::Collection;
use spec::{Diagnostic, Kind, Position, Severity, read};

#[test]
fn written_sets_supply_parameters_and_unused_parameters_have_implicit_sets() {
    let source = with_state(&[
        "a seq of Items with",
        "  a Title",
        "a set of People (Person)",
        "a seq of Reviews",
    ])
    .replace("[Item]", "[Item, Author, Person, Reader]");
    let reading = read(&source);
    assert_eq!(located(&reading), Vec::<String>::new());
    let schema = reading.schema.unwrap();
    assert_eq!(schema.parameters, ["Item", "Author", "Person", "Reader"]);
    let sets: Vec<_> = schema.sets.iter().map(|set| set.name.as_str()).collect();
    assert_eq!(sets, ["Items", "People", "Reviews", "Authors", "Readers"]);
    assert_eq!(schema.sets[0].member.as_deref(), Some("Item"));
    assert_eq!(schema.sets[0].collection, Collection::Seq);
    assert_eq!(schema.sets[0].owner, Owner::Parameter);
    assert_eq!(schema.sets[0].declared, Declared::Written);
    assert_eq!(schema.sets[0].fields[0].ty, Type::Value("Title".into()));
    assert_eq!(schema.sets[1].member.as_deref(), Some("Person"));
    assert_eq!(schema.sets[1].owner, Owner::Parameter);
    assert_eq!(schema.sets[2].owner, Owner::Concept);
    assert_eq!(schema.sets[3].member.as_deref(), Some("Author"));
    assert_eq!(schema.sets[3].collection, Collection::Set);
    assert_eq!(schema.sets[3].owner, Owner::Parameter);
    assert_eq!(schema.sets[3].declared, Declared::Implicit);
    assert!(schema.sets[3].fields.is_empty());
}

#[test]
fn name_errors_keep_the_first_valid_binding() {
    for (parameters, lines, expected, singleton_count) in [
        ("[Item, Item]", &[][..], &["1:24 DuplicateParameter"][..], 0),
        (
            "[Item]",
            &["a set of Items (Product) with", "  a Title"],
            &["10:12 ParameterSetName"],
            0,
        ),
        (
            "[Item]",
            &["a Limits", "a Limits (Limit)"],
            &["11:13 SingletonSingular"],
            1,
        ),
    ] {
        let reading = read(&with_state(lines).replacen("[Item]", parameters, 1));
        assert_eq!(located(&reading), expected, "{lines:?}");
        let schema = reading.schema.unwrap();
        assert_eq!(schema.parameters, ["Item"]);
        let [items] = schema.sets.as_slice() else {
            panic!("expected one set")
        };
        assert_eq!(items.member.as_deref(), Some("Item"));
        assert_eq!(items.declared, Declared::Implicit);
        assert_eq!(schema.singletons.len(), singleton_count);
    }
}

#[test]
fn a_set_needs_a_final_s_or_an_explicit_singular() {
    let (schema, diagnostics) = check(&[
        "a set of People",
        "a seq of Children",
        "a set of Categories (Category)",
        "a set of Diarys",
    ]);
    assert_eq!(
        diagnostics,
        ["10:12 MissingSetSingular", "11:12 MissingSetSingular"]
    );
    assert_eq!(schema.sets[0].name, "People");
    assert_eq!(schema.sets[0].member, None);
    assert_eq!(schema.sets[1].name, "Children");
    assert_eq!(schema.sets[1].member, None);
    assert_eq!(schema.sets[2].member.as_deref(), Some("Category"));
    assert_eq!(schema.sets[3].member.as_deref(), Some("Diary"));
}

#[test]
fn a_missing_set_singular_suggests_a_name_only_when_the_unresolved_uses_agree() {
    let featured = "an optional Featured Person";
    let verified = ["a set of Teams with", "  a Verified Person"];
    let containment = "a Featured Person is Big";
    for uses in [
        &[featured][..],
        &verified,
        &[containment],
        &[featured, verified[0], verified[1], containment],
    ] {
        for (extra, hint) in [
            (
                "",
                "`Person` is used below as a member type: write `a set of People (Person)`.",
            ),
            (
                "a Featured Guest is Big",
                "Write the member type in parentheses, as in `a set of People (Person)`.",
            ),
        ] {
            let mut lines = vec!["a set of People"];
            lines.extend(uses);
            lines.push(extra);
            let reading = read(&with_state(&lines));
            assert_eq!(
                reading.diagnostics[0],
                Diagnostic {
                    kind: Kind::MissingSetSingular,
                    severity: Severity::Error,
                    at: Position {
                        line: 10,
                        column: 12
                    },
                    message: "The name `People` has no final `s` to remove.".into(),
                    hint: Some(hint.into()),
                },
                "{lines:?}",
            );
        }
    }

    let reading = read(&with_state(&[
        "a seq of GuestsPresent",
        "a Featured Guest is Big",
        "a set of Teams with",
        "  a set of Verified Persons",
    ]));
    assert_eq!(
        reading.diagnostics[0].hint.as_deref(),
        Some("Write the member type in parentheses, as in `a seq of People (Person)`."),
    );
}

#[test]
fn two_sets_with_missing_singulars_get_only_the_general_hint() {
    let reading = read(&with_state(&[
        "a set of People",
        "a set of Cattle",
        "an optional Featured Person",
    ]));
    assert_eq!(
        common::located(&reading),
        [
            "10:12 MissingSetSingular",
            "11:12 MissingSetSingular",
            "12:24 UnknownSubsetSet"
        ]
    );
    for diagnostic in &reading.diagnostics[..2] {
        assert_eq!(
            diagnostic.hint.as_deref(),
            Some("Write the member type in parentheses, as in `a set of People (Person)`.",)
        );
    }
}

#[test]
fn a_singleton_has_an_exact_or_optional_count() {
    let (schema, diagnostics) = check(&[
        "a Limits with",
        "  a Duration",
        "an optional Terms with",
        "  a Body",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(schema.singletons[0].count, SingletonCount::Exactly);
    assert_eq!(schema.singletons[1].count, SingletonCount::AtMost);
    assert_eq!(
        field_types(&schema.singletons[0].fields),
        vec![("duration", Type::Value("Duration".into()))]
    );
    assert_eq!(
        field_types(&schema.singletons[1].fields),
        vec![("body", Type::Value("Body".into()))]
    );
}

#[test]
fn two_sets_cannot_have_the_same_member_type() {
    let (schema, diagnostics) = check(&[
        "a set of Reviews",
        "a set of Reports (Review)",
        "a set of Pinned Reviews",
        "a set of Pinned Reports",
        "a set of Notes with",
        "  a Pinned Review",
    ]);
    assert_eq!(
        diagnostics,
        ["11:12 DuplicateMemberType", "13:19 UnknownSubsetSet"]
    );
    assert_eq!(schema.subsets.len(), 1);
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![("pinnedReview", subset_member("Reviews", "Pinned"))]
    );
}

#[test]
fn a_singleton_name_cannot_be_a_set_member_or_parameter_name() {
    let (schema, diagnostics) = check(&[
        "a Reviews",
        "a Review",
        "a Item",
        "a Items",
        "a Limits",
        "a set of Reviews",
    ]);
    assert_eq!(
        diagnostics,
        [
            "10:5 SingletonNameCollision",
            "11:5 SingletonNameCollision",
            "12:5 SingletonNameCollision",
            "13:5 SingletonNameCollision"
        ]
    );
    assert_eq!(schema.singletons.len(), 1);
    assert_eq!(schema.singletons[0].name, "Limits");
}
