//! Classification types and their stages.

mod common;

use common::{check, field_types, stage, subset_member, with_state};
use concept::read;
use concept::schema::{SubsetKind, Type};
use concept::written::Collection;

#[test]
fn a_stage_is_created_for_each_value_of_the_field_with_the_is_line() {
    let (schema, diagnostics) = check(&[
        "a set of Items with",
        "  a previous Status",
        "  a workflow Status is Draft, Published, or Archived",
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
                within: None,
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
        "a set of Flagged Notes with",
        "  a Severity is Major or Minor",
        "a set of Notes with",
        "  a Status is Open or Closed",
    ]);
    assert!(diagnostics.is_empty());
    let qualifiers: Vec<_> = schema
        .subsets
        .iter()
        .map(|subset| subset.qualifier.as_str())
        .collect();
    assert_eq!(qualifiers, ["Flagged", "Major", "Minor", "Open", "Closed"]);
    let classifications: Vec<_> = schema
        .classifications
        .iter()
        .map(|ty| ty.name.as_str())
        .collect();
    assert_eq!(classifications, ["Status", "Severity"]);
}

#[test]
fn late_grades_inherit_released_fields() {
    let mut lines = [
        "a set of Grades with",
        "  a Score",
        "  a Stage is Draft, Released, or Excused",
        "a set of Released Grades with",
        "  a releasedOn Time",
        "  a Timeliness is Late or Punctual",
        "a set of Late Grades with",
        "  a penalty Number",
        "  unique releasedOn",
        "",
    ];
    for repeated in ["", "  a releasedOn Time"] {
        lines[9] = repeated;
        let (schema, _) = check(&lines);
        let late = &schema.subsets[1];
        assert_eq!(late.set, "Grades");
        assert_eq!(
            late.kind,
            SubsetKind::Stage {
                classification: "Timeliness".into(),
                field: "timeliness".into(),
                within: Some("Released".into()),
            }
        );
        assert_eq!(
            field_types(&late.fields),
            [("penalty", Type::Value("Number".into()))]
        );
        assert_eq!(late.uniques[0].fields, ["releasedOn"]);
    }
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
            "  a Status is Draft, Published, or Archived",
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
                within: None,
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
        "  an optional outcome Status is Draft or Published",
        "a set of Items with",
        "  a Status is Published or Draft",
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
        "  a Status is Draft or Published",
        "a set of Posts with",
        "  a Status is Open or Closed",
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
        "  a Status is Open,",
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
fn a_set_and_its_subsets_share_one_stage_namespace() {
    let (schema, _) = check(&[
        "a set of Grades with",
        "  a Status is Draft or Released",
        "a set of Released Grades with",
        "  a Timeliness is Late or Draft",
        "a set of Notices with",
        "  a Late Grade",
        "  a Draft Grade",
    ]);
    assert_eq!(
        field_types(&schema.subsets[0].fields),
        vec![("timeliness", stage("Timeliness"))]
    );
    assert_eq!(
        field_types(&schema.sets[1].fields),
        vec![
            ("lateGrade", subset_member("Grades", "Late")),
            ("draftGrade", subset_member("Grades", "Draft")),
        ]
    );
    assert_eq!(
        schema.subsets[1].kind,
        SubsetKind::Stage {
            classification: "Status".into(),
            field: "status".into(),
            within: None,
        }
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
        let classification = format!("  a rank {ty} is Low or High");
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
fn stages_inherit_through_a_chain_ending_at_a_plain_subset() {
    let (schema, _) = check(&[
        "a set of Reviewed Items with",
        "  a flaggedOn Phase is Early, Early, or Later",
        "  a Reason",
        "  unique score, flaggedOn, and penalty",
        "a set of Major Items with",
        "  a penalty Number",
        "  unique flaggedOn",
        "  a Review is Pending or Reviewed",
        "a set of Flagged Items with",
        "  a flaggedOn Time",
        "  a Severity is Minor or Major",
        "a set of Items with",
        "  a Score",
    ]);
    let reviewed = &schema.subsets[0];
    assert_eq!(
        reviewed.kind,
        SubsetKind::Stage {
            classification: "Review".into(),
            field: "review".into(),
            within: Some("Major".into()),
        }
    );
    assert_eq!(
        schema.subsets[1].kind,
        SubsetKind::Stage {
            classification: "Severity".into(),
            field: "severity".into(),
            within: Some("Flagged".into()),
        }
    );
    assert_eq!(
        field_types(&reviewed.fields),
        [("reason", Type::Value("Reason".into()))]
    );
    assert_eq!(
        reviewed.uniques[0].fields,
        ["score", "flaggedOn", "penalty"]
    );
    assert_eq!(schema.subsets[1].uniques[0].fields, ["flaggedOn"]);
    assert_eq!(schema.value_types, ["Score", "Reason", "Number", "Time"]);
}

#[test]
fn stage_inheritance_cannot_form_a_cycle() {
    let (schema, _) = check(&[
        "a set of First Items with",
        "  a Phase is Second or Open",
        "a set of Second Items with",
        "  a Status is First or Closed",
    ]);
    assert!(matches!(schema.subsets[0].kind, SubsetKind::Plain { .. }));
    assert_eq!(
        schema.subsets[1].kind,
        SubsetKind::Stage {
            classification: "Phase".into(),
            field: "phase".into(),
            within: Some("First".into())
        }
    );
}

#[test]
fn a_classification_with_shared_stage_values_keeps_its_new_stages() {
    for (phase, continuation, stages) in [
        ("  a Phase is Open or Closed", "", 2),
        ("  a Phase is Review,", "    Préparé, Open, or Closed", 4),
    ] {
        let reading = read(&with_state(&[
            "a set of Items with",
            "  a Status is Open or Closed",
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
                    within: None,
                }
            );
        }
    }
}

#[test]
fn sibling_subsets_can_have_classifications_with_the_same_field_name() {
    let (schema, diagnostics) = check(&[
        "a set of First Items with",
        "  a status Visibility is Public or Hidden",
        "a set of Second Items with",
        "  a status Priority is Low or High",
        "a set of Notes with",
        "  a High Item",
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(
        field_types(&schema.subsets[0].fields),
        [("status", stage("Visibility"))]
    );
    assert_eq!(
        field_types(&schema.subsets[1].fields),
        [("status", stage("Priority"))]
    );
    assert_eq!(schema.subsets[5].qualifier, "High");
    assert_eq!(schema.subsets[5].set, "Items");
}

#[test]
fn a_subset_cannot_define_itself_as_a_stage() {
    let (schema, _) = check(&[
        "a set of Published Items with",
        "  a Visibility is Published or Hidden",
    ]);
    assert_eq!(
        schema.subsets[0].kind,
        SubsetKind::Plain {
            collection: Collection::Set
        }
    );
    assert_eq!(schema.subsets[1].qualifier, "Hidden");
    assert_eq!(
        schema.subsets[1].kind,
        SubsetKind::Stage {
            classification: "Visibility".into(),
            field: "visibility".into(),
            within: Some("Published".into()),
        }
    );
}

#[test]
fn each_physical_line_with_a_repeated_or_shared_value_is_reported() {
    let (_, diagnostics) = check(&[
        "a set of Notes with",
        "  a Status is Draft,",
        "    Draft, Open, Open,",
        "    Open, or Closed",
        "  a Phase is Pending, Open,",
        "    Closed, or Deferred",
    ]);
    assert_eq!(
        diagnostics,
        [
            "12:7 RepeatedClassificationValue",
            "13:7 RepeatedClassificationValue",
            "14:25 SharedStageValue",
            "15:7 SharedStageValue",
        ]
    );
}

#[test]
fn a_rejected_owner_does_not_export_classifications_or_hide_conflicts() {
    let (schema, diagnostics) = check(&[
        "a set of Active Lables with",
        "  a Workflow is Open or Closed",
        "  a Mode is Dark or Light",
        "a set of Notes with",
        "  a Workflow is Draft or Done",
        "  a Mode",
    ]);
    assert_eq!(
        diagnostics,
        ["10:19 UnknownSubsetSet", "11:7 ClassificationValuesDiffer"]
    );
    assert_eq!(schema.classifications.len(), 1);
    assert_eq!(schema.classifications[0].values, ["Draft", "Done"]);
    assert_eq!(schema.sets[0].fields[1].ty, Type::Value("Mode".into()));
}

#[test]
fn only_retained_set_field_blocks_export_classifications() {
    let (schema, diagnostics) = check(&[
        "a set of Teams with",
        "  a set of People with",
        "    a Mode is Dark,",
        "      Dark or Light",
        "    a Workflow is Open or Closed",
        "  a Mode",
        "  a Workflow",
        "  a set of Ready Items with",
        "    a Workflow is Draft or Done",
        "a set of Items with",
        "  a Status is Ready or Waiting",
    ]);
    assert_eq!(
        diagnostics,
        [
            "11:5 MissingCollectionSingular",
            "13:9 RepeatedClassificationValue",
            "14:9 ClassificationValuesDiffer",
        ]
    );
    assert_eq!(
        schema
            .classifications
            .iter()
            .map(|ty| ty.name.as_str())
            .collect::<Vec<_>>(),
        ["Workflow", "Status"]
    );
    assert_eq!(schema.classifications[0].values, ["Draft", "Done"]);
    assert_eq!(schema.sets[0].fields[0].ty, Type::Value("Mode".into()));
    assert_eq!(schema.sets[0].fields[1].ty, stage("Workflow"));
}

#[test]
fn a_duplicate_classification_can_name_a_type_and_stages_without_adding_a_field() {
    // There is no clean way to declare these stages without adding a field.
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a flag Status",
        "  a flag Visibility is",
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
