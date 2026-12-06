//! Near misses in subset qualifiers, field names, and value types.

mod common;

use common::{check, with_state};
use spec::read;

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
        reading.schema.unwrap().value_types,
        ["Catgory", "Owenr", "Visibilty"]
    );
}

#[test]
fn pair_fields_can_shadow_fields_of_set_and_subset_members() {
    for element in [
        "  a set of Ingredients with",
        "  a set of Chosen Ingredients with",
    ] {
        let (schema, _) = check(&[
            "a set of Recipes with",
            element,
            "    an Amount",
            "a set of Ingredients with",
            "  an Amount",
            "a set of Chosen Ingredients",
        ]);
        let spec::schema::Type::Collection { fields, .. } = &schema.sets[0].fields[0].ty else {
            panic!("expected a set field");
        };
        assert_eq!(fields[0].name, "amount");
        assert_eq!(schema.sets[1].fields[0].name, "amount");
    }
}

#[test]
fn pair_fields_check_the_element_subset_and_its_ancestors() {
    for owner in ["Active", "Featured", "Chosen", "Skipped"] {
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
        let (schema, _) = check(&state);
        let spec::schema::Type::Collection {
            fields, element, ..
        } = &schema.sets[0].fields[0].ty
        else {
            panic!("expected a set field");
        };
        assert_eq!(fields[0].name, "amount");
        assert_eq!(**element, common::subset_member("Ingredients", "Chosen"));
    }
}

#[test]
fn misleading_collection_names_warn_and_keep_the_resolved_types() {
    let (schema, _) = check(&[
        "a set of Pins with",
        "  a pinned set of Notes",
        "  an items set of Items",
        "a set of Notes",
    ]);
    assert_eq!(schema.value_types, ["Notes", "Items"]);
}

#[test]
fn a_set_name_ending_in_ss_also_infers_its_singular() {
    for (declaration, member) in [
        ("a set of Address", "Addres"),
        ("a seq of Address", "Addres"),
        ("a set of Address (Address)", "Address"),
        ("a set of Addresses", "Addresse"),
    ] {
        let (schema, _) = check(&[declaration]);
        assert_eq!(schema.sets[0].member.as_deref(), Some(member));
    }
}

#[test]
fn irregular_parameter_plurals_keep_the_inferred_type() {
    for (declaration, field, member, value) in [
        ("a set of Categories with", "  a Name", "Categorie", "Name"),
        (
            "a set of Pins with",
            "  a set of Categories",
            "Pin",
            "Categorie",
        ),
    ] {
        let source = with_state(&[declaration, field]).replacen("[Item]", "[Category]", 1);
        let reading = read(&source);
        let schema = reading.schema.unwrap();
        assert_eq!(schema.sets[0].member.as_deref(), Some(member));
        assert_eq!(schema.value_types, [value]);
    }
}
