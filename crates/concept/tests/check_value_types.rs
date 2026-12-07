//! Names that cannot be inferred as value types.

mod common;

use common::{check, field_types, located, with_state};
use concept::{Kind::ValueTypeNameInUse, Severity, read, schema::Type, written::Count};

fn member(set: &str) -> Type {
    Type::Member { set: set.into() }
}

#[test]
fn fields_recover_the_member_type_of_a_stage_a_subset_or_a_set() {
    let (schema, diagnostics) = check(&[
        "a set of Pins with",
        "  a Draft",
        "  a Featured",
        "  a pinned set of Notes with",
        "    an AddedAt",
        "  a set of Picks (Items)",
        "  a set of Notes",
        "a set of Notes with",
        "  a Status is Draft or Published",
        "a set of Featured Items",
    ]);
    assert_eq!(
        diagnostics,
        [
            "11:5 ValueTypeNameInUse",
            "12:5 ValueTypeNameInUse",
            "13:5 ValueTypeNameInUse",
            "15:5 ValueTypeNameInUse",
        ]
    );
    let fields = &schema.sets[0].fields;
    assert_eq!(
        field_types(&fields[..2]),
        [("draft", member("Notes")), ("featured", member("Items"))]
    );
    for (field, set) in fields[2..].iter().zip(["Notes", "Items", "Notes"]) {
        let Type::Collection { element, .. } = &field.ty else {
            panic!("expected a collection field");
        };
        assert_eq!(**element, member(set));
    }
    assert_eq!(fields.len(), 5);
    assert_eq!(schema.value_types, ["AddedAt"]);
}

#[test]
fn signature_inputs_and_outputs_recover_without_registering_the_used_names() {
    let reading = read(
        "\
concept Example [Item]
purpose
principle
state
  a set of Items with
    a Status is Draft or Published
  a set of Featured Items
actions
  submit (Draft) : (Featured)
  pick (chosen: set of Items) : (Receipt)
queries
  featured (Featured) : optional (drafts: seq of Draft)
",
    );
    assert_eq!(
        located(&reading),
        [
            "9:11 ValueTypeNameInUse",
            "10:24 ValueTypeNameInUse",
            "12:13 ValueTypeNameInUse",
        ]
    );
    assert!(reading.diagnostics.iter().all(|diagnostic| {
        diagnostic.kind == ValueTypeNameInUse && diagnostic.severity == Severity::Error
    }));
    let schema = reading.schema.unwrap();
    assert_eq!(schema.actions[0].inputs[0].ty, member("Items"));
    assert_eq!(schema.actions[0].outputs[0].ty, member("Items"));
    assert_eq!(schema.actions[1].inputs[0].name, "chosen");
    assert_eq!(schema.actions[1].inputs[0].count, Count::Set);
    assert_eq!(schema.actions[1].inputs[0].ty, member("Items"));
    assert_eq!(schema.queries[0].inputs[0].ty, member("Items"));
    assert_eq!(schema.queries[0].outputs[0].count, Count::Seq);
    assert_eq!(schema.queries[0].outputs[0].ty, member("Items"));
    assert_eq!(schema.value_types, ["Receipt"]);
}

#[test]
fn names_shared_across_sets_do_not_recover_to_an_arbitrary_member_type() {
    let source = with_state(&[
        "a set of Notes with",
        "  a Review is Draft or Published",
        "a set of Draft Items",
        "a set of Published Notes",
        "a set of Items Notes",
        "a set of Copies with",
        "  a Draft",
        "  an Items",
        "  a Published",
    ])
    .replace(
        "  act ()",
        "  save (Draft, Published)\nqueries\n  lookup (Receipt) : (Draft)",
    );
    let reading = read(&source);
    assert_eq!(
        located(&reading),
        [
            "16:5 ValueTypeNameInUse",
            "17:5 ValueTypeNameInUse",
            "18:5 ValueTypeNameInUse",
            "21:9 ValueTypeNameInUse",
            "23:23 ValueTypeNameInUse",
        ]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(
        field_types(&schema.sets[1].fields),
        [("published", member("Notes"))]
    );
    assert_eq!(schema.actions[0].inputs.len(), 1);
    assert_eq!(schema.actions[0].inputs[0].ty, member("Notes"));
    assert!(schema.queries.is_empty());
    assert!(schema.value_types.is_empty());
}

#[test]
fn classification_values_with_no_set_are_not_new_value_types() {
    let (schema, diagnostics) = check(&[
        "a Settings with",
        "  a Theme is Dark or Light",
        "  a Dark",
        "  a set of Entries (Entry) with",
        "    a Status is Draft or Published",
        "  a Draft",
    ]);
    assert_eq!(
        diagnostics,
        ["12:5 ValueTypeNameInUse", "15:5 ValueTypeNameInUse"]
    );
    assert_eq!(schema.value_types, ["Entry"]);
    assert_eq!(schema.singletons[0].fields.len(), 2);
}

#[test]
fn a_set_with_no_member_type_still_reserves_its_name() {
    let (schema, diagnostics) = check(&["a set of People", "a set of Pins with", "  a People"]);
    assert_eq!(
        diagnostics,
        ["10:12 MissingSetSingular", "12:5 ValueTypeNameInUse"]
    );
    assert!(schema.sets[1].fields.is_empty());
    assert!(schema.value_types.is_empty());
}
