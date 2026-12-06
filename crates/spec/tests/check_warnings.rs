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
fn keyword_hints_allow_lowercase_typos_and_wrong_case() {
    for (line, hint) in [
        (
            "  a Seat wth",
            "Write a field such as `a Title`, a `unique` line, or a `Rule:` line.",
        ),
        (
            "  a Width !",
            "Write a field such as `a Title`, a `unique` line, or a `Rule:` line.",
        ),
        (
            "  a width Width !",
            "Did you mean `with` instead of `width`?",
        ),
        ("  a With !", "Did you mean `with` instead of `With`?"),
    ] {
        let reading = read(&with_state(&["a set of Notes with", line]));
        assert_eq!(located(&reading), ["11:5 UnrecognizedLine"], "{line}");
        assert_eq!(reading.diagnostics[0].hint.as_deref(), Some(hint), "{line}");
    }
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
    assert_eq!(reading.schema.unwrap().sets[0].member, "Categorie");
}

#[test]
fn a_pair_field_and_the_later_elements_field_are_both_kept() {
    let (schema, diagnostics) = check(&[
        "a set of Recipes with",
        "  a set of Ingredients with",
        "    an Amount",
        "a set of Ingredients with",
        "  an Amount",
    ]);
    assert_eq!(diagnostics, ["12:7 PairFieldShadowsElementField"]);
    let spec::schema::Type::Collection { fields, .. } = &schema.sets[0].fields[0].ty else {
        panic!("expected a set field");
    };
    assert_eq!(fields[0].name, "amount");
    assert_eq!(schema.sets[1].fields[0].name, "amount");
}

#[test]
fn a_value_type_named_like_a_set_is_kept_after_warning() {
    let (schema, diagnostics) = check(&[
        "a set of Pins with",
        "  a pinned set of Notes",
        "a set of Notes",
    ]);
    assert_eq!(diagnostics, ["11:5 ValueTypeIsSetName"]);
    assert_eq!(schema.value_types, ["Notes"]);
}
