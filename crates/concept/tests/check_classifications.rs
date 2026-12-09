//! Classification types and their stages.

mod common;

use common::{check, field_types, stage, subset_member, with_state};
use concept::read;
use concept::schema::{SubsetKind, Type};

#[test]
fn a_stage_is_created_for_each_value_of_the_field_with_that_is() {
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  a previous Status",
        "  a workflow Status that is Draft, Published, or Archived",
        "a set of Published Items with",
        "  a publishedAt Time",
        "  a unique Code",
        "a set of Pinned Items",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    let qualifiers: Vec<_> = schema
        .subsets
        .iter()
        .map(|subset| subset.qualifier.as_str())
        .collect();
    assert_eq!(qualifiers, ["Published", "Pinned", "Draft", "Archived"]);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        [("previous", stage("Status")), ("workflow", stage("Status"))],
    );
    for stage in [&schema.subsets[0], &schema.subsets[2], &schema.subsets[3]] {
        assert_eq!(stage.set, "Items");
        assert_eq!(
            stage.kind,
            SubsetKind::Stage {
                classification: "Status".into(),
                field: "workflow".into(),
            }
        );
    }
    let published = &schema.subsets[0];
    assert_eq!(
        field_types(&published.fields),
        vec![
            ("publishedAt", Type::Value("Time".into())),
            ("code", Type::Value("Code".into()))
        ]
    );
    assert_eq!(published.uniques[0].fields, ["code"]);
    assert!(schema.subsets[2].fields.is_empty());
}

#[test]
fn undeclared_stages_follow_source_order_after_declared_subsets() {
    let (schema, diagnostics) = check(&[
        "a set of Flagged Notes",
        "a set of Notes with",
        "  a Status that is Open or Closed",
        "  a Severity that is Major or Minor",
    ]);
    assert!(diagnostics.is_empty());
    let qualifiers: Vec<_> = schema
        .subsets
        .iter()
        .map(|subset| subset.qualifier.as_str())
        .collect();
    assert_eq!(qualifiers, ["Flagged", "Open", "Closed", "Major", "Minor"]);
    let classifications: Vec<_> = schema
        .classifications
        .iter()
        .map(|ty| ty.name.as_str())
        .collect();
    assert_eq!(classifications, ["Status", "Severity"]);
}

#[test]
fn a_declared_stage_must_use_a_set() {
    use concept::Kind::{DuplicateSubset, StageDeclaration};

    for (draft_declaration, kind) in [
        ("", StageDeclaration),
        ("a set of Draft Items", DuplicateSubset),
    ] {
        let reading = read(&with_state(&[
            "a set of Items with",
            "  a Status that is Draft, Published, or Archived",
            draft_declaration,
            "a seq of Draft Items",
            "an optional Published Item",
            "a Archived Item",
            "a set of Notes with",
            "  a Published Item",
        ]));
        assert!(reading.diagnostics.iter().map(|d| d.kind).eq([
            kind,
            StageDeclaration,
            StageDeclaration
        ]));
        let schema = reading.schema.unwrap();
        assert_eq!(schema.subsets.len(), 3);
        assert_eq!(schema.subsets[0].qualifier, "Draft");
        assert_eq!(
            schema.subsets[0].kind,
            SubsetKind::Stage {
                classification: "Status".into(),
                field: "status".into(),
            }
        );
        assert_eq!(
            schema.sets[1].fields[0].ty,
            subset_member("Items", "Published")
        );
    }
}

#[test]
fn classification_types_can_be_shared_across_sets_and_keep_the_first_value_order() {
    let (schema, diagnostics) = check(&[
        "a set of Reviews with",
        "  an optional outcome Status that is Draft or Published",
        "a set of Items with",
        "  a Status that is Published or Draft",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(schema.classifications.len(), 1);
    assert_eq!(schema.classifications[0].values, ["Draft", "Published"]);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![("outcome", stage("Status"))]
    );
    assert!(schema.sets[0].fields[0].optional);
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![("status", stage("Status"))]
    );
    assert_eq!(schema.subsets.len(), 4);
}

#[test]
fn a_classification_with_different_values_keeps_its_field_and_stages() {
    let (schema, _) = check(&[
        "a set of Reviews with",
        "  a Status that is Draft or Published",
        "a set of Posts with",
        "  a Status that is Open or Closed",
        "a set of Notices with",
        "  a Open Post",
        "  a Closed Post",
    ]);
    assert_eq!(schema.classifications[0].values, ["Draft", "Published"]);
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![("status", stage("Status"))]
    );
    assert_eq!(
        field_types(&schema.sets[2].fields),
        vec![
            ("openPost", subset_member("Posts", "Open")),
            ("closedPost", subset_member("Posts", "Closed")),
        ]
    );
}

#[test]
fn a_classification_with_a_repeated_value_keeps_each_distinct_stage() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a Status that is Open,",
        "    Re\u{301}vise\u{301}, or Open",
        "  a Open Note",
    ]));
    let schema = reading.schema.unwrap();
    assert_eq!(schema.classifications[0].values, ["Open", "Révisé"]);
    assert_eq!(schema.subsets.len(), 2);
    assert_eq!(
        field_types(&schema.sets[0].fields),
        vec![
            ("status", stage("Status")),
            ("openNote", subset_member("Notes", "Open")),
        ]
    );
}

#[test]
fn a_classification_type_cannot_share_a_member_parameter_or_singleton_name() {
    for (declaration, ty, first) in [
        (Some("a set of Priorities (Priority)"), "Priority", true),
        (Some("a set of Priorities (Priority)"), "Priority", false),
        (None, "Item", false),
        (Some("a Mode"), "Mode", false),
    ] {
        let classification = format!("  a rank {ty} that is Low or High");
        let mut state = vec!["a set of Orders with", &classification];
        if let Some(declaration) = declaration {
            if first {
                state.insert(0, declaration);
            } else {
                state.push(declaration);
            }
        }
        state.extend(["a set of Notices with", "  a High Order"]);
        let reading = read(&with_state(&state));
        let schema = reading.schema.unwrap();
        let orders = schema.sets.iter().find(|set| set.name == "Orders").unwrap();
        assert_eq!(field_types(&orders.fields), [("rank", stage(ty))]);
        let notices = schema
            .sets
            .iter()
            .find(|set| set.name == "Notices")
            .unwrap();
        assert_eq!(
            field_types(&notices.fields),
            [("highOrder", subset_member("Orders", "High"))]
        );
    }
}

#[test]
fn a_classification_with_shared_stage_values_keeps_its_new_stages() {
    for (phase, continuation, stages) in [
        ("  a Phase that is Open or Closed", "", 2),
        (
            "  a Phase that is Review,",
            "    Préparé, Open, or Closed",
            4,
        ),
    ] {
        let reading = read(&with_state(&[
            "a set of Items with",
            "  a Status that is Open or Closed",
            phase,
            continuation,
        ]));
        let schema = reading.schema.unwrap();
        assert_eq!(schema.subsets.len(), stages);
        for subset in &schema.subsets[2..] {
            assert_eq!(
                subset.kind,
                SubsetKind::Stage {
                    classification: "Phase".into(),
                    field: "phase".into(),
                }
            );
        }
    }
}

#[test]
fn each_physical_line_with_a_repeated_or_shared_value_is_reported() {
    let (_, diagnostics) = check(&[
        "a set of Notes with",
        "  a Status that is Draft,",
        "    Draft, Open, Open,",
        "    Open, or Closed",
        "  a Phase that is Pending, Open,",
        "    Closed, or Deferred",
    ]);
    assert_eq!(
        diagnostics,
        [
            "12:7 RepeatedClassificationValue",
            "13:7 RepeatedClassificationValue",
            "14:30 SharedStageValue",
            "15:7 SharedStageValue",
        ]
    );
}

#[test]
fn a_rejected_owner_does_not_export_classifications_or_hide_conflicts() {
    let (schema, diagnostics) = check(&[
        "a set of Active Lables with",
        "  a Workflow that is Open or Closed",
        "  a Mode that is Dark or Light",
        "a set of Notes with",
        "  a Workflow that is Draft or Done",
        "  a Mode",
    ]);
    assert_eq!(
        diagnostics,
        [
            "10:19 UnknownSubsetSet",
            "11:5 ClassificationOutsideTopLevelCollection",
            "12:5 ClassificationOutsideTopLevelCollection"
        ]
    );
    assert_eq!(schema.classifications.len(), 1);
    assert_eq!(schema.classifications[0].values, ["Draft", "Done"]);
    assert_eq!(schema.sets[0].fields[1].ty, Type::Value("Mode".into()));
}

#[test]
fn a_duplicate_classification_can_name_a_type_and_stages_without_adding_a_field() {
    // There is no clean way to declare these stages without adding a field.
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a flag Status",
        "  a flag Visibility that is",
        "    Hidden, Visible, or Hidden",
        "a set of Notices with",
        "  a Hidden Note",
        "  a Visibility",
    ]));
    assert_eq!(
        common::located(&reading),
        ["12:5 DuplicateField", "13:27 RepeatedClassificationValue"]
    );
    let schema = reading.schema.unwrap();
    assert_eq!(
        field_types(&schema.sets[0].fields),
        [("flag", Type::Value("Status".into()))]
    );
    assert_eq!(
        field_types(&schema.sets[1].fields),
        [
            ("hiddenNote", subset_member("Notes", "Hidden")),
            ("visibility", stage("Visibility"))
        ]
    );
}

#[test]
fn classifications_outside_top_level_collections_do_not_export_types_or_stages() {
    let reading = read(&with_state(&[
        "a seq of Tasks with",
        "  a Status that is Open or Closed",
        "  a set of Items with",
        "    a PairStatus that is Packed or Loose",
        "a set of Open Tasks with",
        "  an optional Outcome that is Upheld or Dismissed",
        "a set of Pinned Tasks with",
        "  a Priority that is High or Low",
        "a Settings with",
        "  a Theme that is Dark or Light",
    ]));
    assert_eq!(
        common::located(&reading),
        [
            "13:7 ClassificationOutsideTopLevelCollection",
            "15:5 ClassificationOutsideTopLevelCollection",
            "17:5 ClassificationOutsideTopLevelCollection",
            "19:5 ClassificationOutsideTopLevelCollection",
        ]
    );
    assert!(reading.diagnostics.iter().map(|d| d.hint.as_deref()).eq([
        Some("Remove `that is` and the values to make `PairStatus` a value type."),
        Some("Move it to the block of `Tasks`."),
        Some("Move it to the block of `Tasks`."),
        Some("Remove `that is` and the values to make `Theme` a value type."),
    ]));
    let schema = reading.schema.unwrap();
    assert_eq!(schema.classifications.len(), 1);
    assert_eq!(schema.classifications[0].name, "Status");
    assert_eq!(
        schema
            .subsets
            .iter()
            .map(|s| s.qualifier.as_str())
            .collect::<Vec<_>>(),
        ["Open", "Pinned", "Closed"],
    );
    assert!(schema.subsets.iter().all(|s| s.fields.is_empty()));
}
