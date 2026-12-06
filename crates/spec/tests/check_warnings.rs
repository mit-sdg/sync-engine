//! Near misses in subset qualifiers, field names, and value types.

mod common;

use common::{FIRST_STATE_LINE, with_state};
use spec::{Kind, Position, Reading, Severity, read};

fn check_warnings(reading: &Reading, expected: &[(Kind, usize, usize)]) {
    let actual: Vec<_> = reading
        .diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.kind, diagnostic.severity, diagnostic.at))
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|&(kind, line, column)| {
            (
                kind,
                Severity::Warning,
                Position {
                    line: FIRST_STATE_LINE + line,
                    column,
                },
            )
        })
        .collect();
    assert_eq!(actual, expected, "{:?}", reading.diagnostics);
}

#[test]
fn subset_qualifiers_can_be_mistaken_for_another_set_or_parameter() {
    let reading = read(&with_state(&[
        "a set of Recipe Ingredients",
        "a set of Ingredients",
        "a set of Recipes",
        "a set of Item Ingredients",
    ]));
    check_warnings(
        &reading,
        &[
            (Kind::AccidentalSubset, 0, 12),
            (Kind::AccidentalSubset, 3, 12),
        ],
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.subsets[0].qualifier, "Recipe");
    assert_eq!(schema.subsets[1].qualifier, "Item");
}

#[test]
fn other_qualifiers_and_per_owner_fields_are_clear() {
    let reading = read(&with_state(&[
        "a set of Ingredients",
        "a set of Fresh Ingredients",
        "a set of Ingredient Ingredients",
        "a set of RecipeIngredients",
        "a set of Recipes with",
        "  a set of Ingredients with",
        "    an Amount",
    ]));
    check_warnings(&reading, &[]);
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
    ]));
    check_warnings(
        &reading,
        &[
            (Kind::KeywordLikeField, 1, 8),
            (Kind::KeywordLikeField, 2, 7),
            (Kind::KeywordLikeField, 3, 7),
            (Kind::KeywordLikeField, 5, 10),
        ],
    );
    assert_eq!(reading.schema.unwrap().sets[0].fields[0].name, "optinal");
}

#[test]
fn inferred_field_names_can_also_resemble_keywords() {
    let reading = read(&with_state(&["a Limits with", "  a Optinal"]));
    check_warnings(&reading, &[(Kind::KeywordLikeField, 1, 7)]);
}

#[test]
fn keywords_used_as_intended_and_other_field_names_are_clear() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  an optional Text",
        "  a unique Title",
        "  a seat Number",
        "  a sex Text",
        "  a state Status is Open or Closed",
        "  a set of Tags with",
        "    a Code",
        "  a seq of Items",
    ]));
    check_warnings(&reading, &[]);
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
    check_warnings(
        &reading,
        &[
            (Kind::NearValueType, 1, 5),
            (Kind::NearValueType, 2, 5),
            (Kind::NearValueType, 4, 5),
        ],
    );
    assert_eq!(
        reading.schema.unwrap().value_types,
        ["Catgory", "Owenr", "Visibilty"]
    );
}

#[test]
fn both_names_need_five_letters_for_a_spelling_warning() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a Code",
        "  a Mode is Low or High",
        "  a Time is Early or Late",
        "  a Times",
        "  a Modl",
        "  a Model is Basic or Advanced",
    ]));
    check_warnings(&reading, &[]);
}

#[test]
fn resolved_types_and_distant_value_types_are_clear() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a Category",
        "  a source Item",
        "  a Visibility is Shown or Hidden",
        "  a savedVisibility Visibility",
        "  a Text",
        "  a X",
        "a set of Categories (Category)",
    ]));
    check_warnings(&reading, &[]);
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
    check_warnings(
        &reading,
        &[
            (Kind::ImplicitSetSingular, 3, 5),
            (Kind::ImplicitSetSingular, 4, 5),
        ],
    );
    assert_eq!(reading.schema.unwrap().sets[0].member, "Categorie");
}

#[test]
fn a_plural_ending_in_es_can_need_an_explicit_singular() {
    let reading = read(&with_state(&[
        "a set of Classes",
        "a set of Boxes",
        "a Limits with",
        "  a Class",
        "  a Box",
    ]));
    check_warnings(
        &reading,
        &[
            (Kind::ImplicitSetSingular, 3, 5),
            (Kind::ImplicitSetSingular, 4, 5),
        ],
    );
}

#[test]
fn a_shared_stem_does_not_imply_a_plural_near_miss() {
    let reading = read(&with_state(&["a set of Votes with", "  a Voter"]));
    check_warnings(&reading, &[]);
}

#[test]
fn a_set_with_an_explicit_singular_does_not_get_a_plural_suggestion() {
    let reading = read(&with_state(&[
        "a set of Categories (Grouping)",
        "a Limits with",
        "  a Category",
    ]));
    check_warnings(&reading, &[]);
}

#[test]
fn a_value_type_warns_once_at_its_first_checked_use() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a set of Tags with",
        "    a Pesron",
        "  a sources seq of Pesron",
        "a set of Pinned Notes with",
        "  a previous Pesron",
        "a set of People (Person)",
    ]));
    check_warnings(&reading, &[(Kind::NearValueType, 2, 7)]);
}

#[test]
fn a_collection_element_can_be_a_value_type_near_miss() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a set of Pesrons",
        "a Limits with",
        "  a source Pesron",
        "a set of People (Person)",
    ]));
    check_warnings(&reading, &[(Kind::NearValueType, 1, 5)]);
}
