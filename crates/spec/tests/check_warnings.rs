//! Near misses in subset qualifiers, field names, and value types.

mod common;

use common::{check, located, with_state};
use spec::read;

#[test]
fn subset_qualifiers_can_be_mistaken_for_another_set_or_parameter() {
    let reading = read(&with_state(&[
        "a set of Recipe Ingredients",
        "a set of Ingredients",
        "a set of Recipes",
        "a set of Item Ingredients",
    ]));
    assert_eq!(
        located(&reading),
        ["10:12 AccidentalSubset", "13:12 AccidentalSubset"]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets[0].qualifier, "Recipe");
    assert_eq!(schema.subsets[1].qualifier, "Item");
}

#[test]
fn field_names_near_keywords_point_to_the_name() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  an optinal Note",
        "  a uniqe Email",
        "  a uniqu Status is Open or Closed",
        "  a set of Tags with",
        "    an optionl Code",
        "  a set of Optionals",
        "  an Optiona",
    ]));
    assert_eq!(
        located(&reading),
        [
            "11:8 KeywordLikeField",
            "12:7 KeywordLikeField",
            "13:7 KeywordLikeField",
            "15:10 KeywordLikeField"
        ]
    );
    assert_eq!(reading.schema.unwrap().sets[0].fields[0].name, "optinal");
}

#[test]
fn value_types_can_resemble_member_parameter_and_classification_types() {
    let source = with_state(&[
        "a set of Notes with",
        "  a Catgory",
        "  a source Owenr",
        "  a Visibility is Shown or Hidden",
        "  a Visibilty",
        "a set of Categories (Category)",
    ])
    .replacen("[Item]", "[Owner]", 1);
    let reading = read(&source);
    assert_eq!(
        located(&reading),
        [
            "11:5 NearValueType",
            "12:5 NearValueType",
            "14:5 NearValueType"
        ]
    );
    assert_eq!(
        reading.schema.unwrap().value_types,
        ["Catgory", "Owenr", "Visibilty"]
    );
}

#[test]
fn a_plural_near_miss_suggests_an_explicit_singular() {
    let reading = read(&with_state(&[
        "a set of Categories",
        "a set of Catgorys",
        "a Limits with",
        "  a Category",
        "  a City",
        "a set of Cities",
    ]));
    assert_eq!(
        located(&reading),
        ["13:5 ImplicitSetSingular", "14:5 ImplicitSetSingular"]
    );
    assert_eq!(
        reading.schema.unwrap().sets[0].member.as_deref(),
        Some("Categorie")
    );
}

#[test]
fn pair_fields_can_shadow_fields_of_set_and_subset_members() {
    for element in [
        "  a set of Ingredients with",
        "  a set of Chosen Ingredients with",
    ] {
        let (schema, diagnostics) = check(&[
            "a set of Recipes with",
            element,
            "    an Amount",
            "a set of Ingredients with",
            "  an Amount",
            "a set of Chosen Ingredients",
        ]);
        assert_eq!(
            diagnostics,
            ["12:7 PairFieldShadowsElementField"],
            "{element}"
        );
        let spec::schema::Type::Collection { fields, .. } = &schema.sets[0].fields[0].ty else {
            panic!("expected a set field");
        };
        assert_eq!(fields[0].name, "amount");
        assert_eq!(schema.sets[1].fields[0].name, "amount");
    }
}

#[test]
fn pair_fields_check_the_element_subset_and_its_ancestors() {
    let warning = ["12:7 PairFieldShadowsElementField"];
    for (owner, expected) in [
        ("Active", &warning[..]),
        ("Featured", &warning[..]),
        ("Chosen", &warning[..]),
        ("Skipped", &[][..]),
    ] {
        let amount = |subset| if owner == subset { "  an Amount" } else { "" };
        let declaration = format!("a set of {owner} Ingredients with");
        let mut state = vec![
            "a set of Recipes with",
            "  a set of Chosen Ingredients with",
            "    an Amount",
            "a set of Ingredients",
            "a set of Active Ingredients with",
            "  a Feature is Featured or Spare",
            amount("Active"),
            "a set of Featured Ingredients with",
            "  a Selection is Chosen or Skipped",
            amount("Featured"),
        ];
        if matches!(owner, "Chosen" | "Skipped") {
            state.extend([declaration.as_str(), "  an Amount"]);
        }
        let (schema, diagnostics) = check(&state);
        assert_eq!(diagnostics, expected, "{state:?}");
        let spec::schema::Type::Collection { fields, .. } = &schema.sets[0].fields[0].ty else {
            panic!("expected a set field");
        };
        assert_eq!(fields[0].name, "amount");
    }
}

#[test]
fn misleading_collection_names_warn_and_keep_the_resolved_types() {
    let (schema, diagnostics) = check(&[
        "a set of Pins with",
        "  a pinned set of Notes",
        "  an items set of Items",
        "a set of Notes",
    ]);
    assert_eq!(
        diagnostics,
        ["11:5 ValueTypeIsSetName", "12:5 ValueTypeIsSetName"]
    );
    assert_eq!(schema.value_types, ["Notes", "Items"]);
}

#[test]
fn only_a_set_name_ending_in_ss_without_an_explicit_singular_warns() {
    for (declaration, member, expected) in [
        (
            "a set of Address",
            "Addres",
            &["10:12 SingularLookingSetName"][..],
        ),
        (
            "a seq of Address",
            "Addres",
            &["10:12 SingularLookingSetName"],
        ),
        ("a set of Address (Address)", "Address", &[]),
        ("a set of Addresses", "Addresse", &[]),
    ] {
        let (schema, diagnostics) = check(&[declaration]);
        assert_eq!(diagnostics, expected, "{declaration}");
        assert_eq!(schema.sets[0].member.as_deref(), Some(member));
    }
}

#[test]
fn irregular_parameter_plurals_suggest_writing_the_singular() {
    for (declaration, field, diagnostic, member, value) in [
        (
            "a set of Categories with",
            "  a Name",
            "10:12 ImplicitParameterSingular",
            "Categorie",
            "Name",
        ),
        (
            "a set of Pins with",
            "  a set of Categories",
            "11:5 ImplicitParameterSingular",
            "Pin",
            "Categorie",
        ),
    ] {
        let source = with_state(&[declaration, field]).replacen("[Item]", "[Category]", 1);
        let reading = read(&source);
        assert_eq!(located(&reading), [diagnostic]);
        assert!(
            reading.diagnostics[0]
                .hint
                .as_deref()
                .unwrap()
                .contains("`Categories (Category)`")
        );
        let schema = reading.schema.unwrap();
        assert_eq!(schema.sets[0].member.as_deref(), Some(member));
        assert_eq!(schema.value_types, [value]);
    }
}
