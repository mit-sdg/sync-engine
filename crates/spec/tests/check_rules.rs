//! Uniqueness lines and containment sentences.

mod common;

use common::{FIRST_STATE_LINE, kinds, with_state};
use spec::schema::{ContainmentRule, Type};
use spec::{Kind, Position, Severity, read};

#[test]
fn unique_lines_and_modifiers_keep_their_order_in_a_set() {
    let reading = read(&with_state(&[
        "a set of Votes with",
        "  unique item and voter",
        "  an Item",
        "  a unique Voter",
        "  a Kind is Approval or Objection",
        "  unique item, voter, and kind",
    ]));
    assert_eq!(kinds(&reading), []);
    let schema = reading.schema.unwrap();
    let uniques = &schema.sets[0].uniques;
    assert_eq!(uniques.len(), 3);
    assert_eq!(uniques[0].fields, ["item", "voter"]);
    assert_eq!(uniques[1].fields, ["voter"]);
    assert_eq!(uniques[2].fields, ["item", "voter", "kind"]);
}

#[test]
fn unique_lines_in_subsets_use_local_and_set_fields() {
    let reading = read(&with_state(&[
        "a set of Verified Users with",
        "  a verifiedOn Time",
        "  unique email and verifiedOn",
        "a set of Active Users with",
        "  a Team",
        "  unique email and team",
        "an optional Featured User with",
        "  unique email",
        "a set of Users with",
        "  an Email",
        "  a Status is Active or Inactive",
    ]));
    assert_eq!(kinds(&reading), []);
    let schema = reading.schema.unwrap();
    assert!(schema.sets[0].uniques.is_empty());
    assert_eq!(schema.subsets[0].qualifier, "Verified");
    assert_eq!(schema.subsets[0].uniques[0].fields, ["email", "verifiedOn"]);
    assert_eq!(schema.subsets[1].qualifier, "Active");
    assert_eq!(schema.subsets[1].uniques[0].fields, ["email", "team"]);
    assert_eq!(schema.subsets[2].qualifier, "Featured");
    assert_eq!(schema.subsets[2].uniques[0].fields, ["email"]);
}

#[test]
fn unique_lines_report_out_of_scope_names_at_their_positions() {
    let state = [
        "a set of Users with",
        "  a Name",
        "  a Status is Active or Inactive",
        "  unique name and verifiedOn",
        "  a set of Roles with",
        "    a Label",
        "    unique label and name",
        "a set of Verified Users with",
        "  a verifiedOn Time",
        "  unique status and label",
        "a set of Active Users with",
        "  unique name and verifiedOn",
    ];
    let reading = read(&with_state(&state));
    assert_eq!(kinds(&reading), [Kind::UnknownUniqueField; 4]);
    for (diagnostic, (line, name)) in reading.diagnostics.iter().zip([
        (3, "verifiedOn"),
        (6, "name"),
        (9, "label"),
        (11, "verifiedOn"),
    ]) {
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(
            diagnostic.at,
            Position {
                line: FIRST_STATE_LINE + line,
                column: state[line].find(name).unwrap() + 3
            }
        );
    }
    let schema = reading.schema.unwrap();
    assert!(schema.sets[0].uniques.is_empty());
    assert!(
        schema
            .subsets
            .iter()
            .all(|subset| subset.uniques.is_empty())
    );
    let Type::Collection { uniques, .. } = &schema.sets[0].fields[2].ty else {
        panic!("expected a collection field")
    };
    assert!(uniques.is_empty());
}

#[test]
fn unique_lines_warn_about_optional_fields_and_keep_the_constraint() {
    let reading = read(&with_state(&[
        "a set of Users with",
        "  an optional Email",
        "  a Name",
        "  unique name",
        "  unique email and name",
        "  a set of Roles with",
        "    an optional Label",
        "    unique label",
        "a set of Verified Users with",
        "  an optional Region",
        "  unique email and region",
    ]));
    assert_eq!(kinds(&reading), [Kind::OptionalUniqueField; 4]);
    for (diagnostic, name) in reading
        .diagnostics
        .iter()
        .zip(["email", "label", "email", "region"])
    {
        assert_eq!(diagnostic.severity, Severity::Warning);
        assert!(diagnostic.message.contains(&format!("`{name}`")));
    }
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].uniques[0].fields, ["name"]);
    assert_eq!(schema.sets[0].uniques[1].fields, ["email", "name"]);
    assert_eq!(schema.subsets[0].uniques[0].fields, ["email", "region"]);
    let Type::Collection { uniques, .. } = &schema.sets[0].fields[2].ty else {
        panic!("expected a collection field")
    };
    assert_eq!(uniques[0].fields, ["label"]);
}

#[test]
fn unique_lines_reject_collection_fields_in_their_scope() {
    let reading = read(&with_state(&[
        "a set of Notes with",
        "  a Title",
        "  a set of Tags",
        "  an items seq of Item",
        "  unique title",
        "  unique tags",
        "a set of Pinned Notes with",
        "  unique title and items",
    ]));
    assert_eq!(kinds(&reading), [Kind::UniqueCollection; 2]);
    assert_eq!(
        reading.diagnostics[0].at,
        Position {
            line: FIRST_STATE_LINE + 5,
            column: 12
        }
    );
    assert_eq!(
        reading.diagnostics[1].at,
        Position {
            line: FIRST_STATE_LINE + 7,
            column: 22
        }
    );
    let schema = reading.schema.unwrap();
    assert_eq!(schema.sets[0].uniques.len(), 1);
    assert_eq!(schema.sets[0].uniques[0].fields, ["title"]);
    assert!(schema.subsets[0].uniques.is_empty());
}

#[test]
fn a_singleton_rejects_its_own_unique_line_but_can_have_one_in_a_set_field() {
    let reading = read(&with_state(&[
        "a Blocklist with",
        "  a Name",
        "  unique name",
        "  a set of Entries with",
        "    a Word",
        "    unique word",
        "    a set of Tags with",
        "      a Label",
        "      unique label",
        "    unique word and name",
        "an optional Limits with",
        "  unique missing",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::UniqueSingletonLine,
            Kind::UnknownUniqueField,
            Kind::UniqueSingletonLine
        ]
    );
    let schema = reading.schema.unwrap();
    let Type::Collection {
        fields, uniques, ..
    } = &schema.singletons[0].fields[1].ty
    else {
        panic!("expected a collection field")
    };
    assert_eq!(uniques.len(), 1);
    assert_eq!(uniques[0].fields, ["word"]);
    let Type::Collection { uniques, .. } = &fields[1].ty else {
        panic!("expected a nested collection field")
    };
    assert_eq!(uniques[0].fields, ["label"]);
}

#[test]
fn unique_lines_skip_fields_rejected_earlier_and_report_independent_names() {
    let reading = read(&with_state(&[
        "a set of Verified Users with",
        "  unique email",
        "  unique email and missing",
        "a set of Users with",
        "  an email Unknown Address",
        "  a email Text",
        "  a Status is Active, Active, or Dormant",
        "  unique status",
        "  a set of Roles with",
        "    a Code",
        "    unique code",
        "  a roles set of Role with",
        "    unique missing",
        "a set of People with",
        "  unique name",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::UnknownUniqueField,
            Kind::UnknownSubsetMember,
            Kind::DuplicateField,
            Kind::RepeatedClassificationValue,
            Kind::DuplicateField,
            Kind::MissingSetSingular,
        ]
    );
    let schema = reading.schema.unwrap();
    assert!(schema.sets[0].uniques.is_empty());
    assert!(schema.subsets[0].uniques.is_empty());
    let Type::Collection { uniques, .. } = &schema.sets[0].fields[0].ty else {
        panic!("expected a collection field")
    };
    assert_eq!(uniques[0].fields, ["code"]);
}

fn containment(set: &str, subject: Option<&str>, target: &str) -> ContainmentRule {
    ContainmentRule {
        set: set.into(),
        subject: subject.map(str::to_owned),
        target: target.into(),
    }
}

#[test]
fn containment_resolves_plain_subsets_singleton_subsets_and_stages_in_source_order() {
    let reading = read(&with_state(&[
        "a Trusted User is Verified",
        "a Featured User is Trusted",
        "a set of Trusted People",
        "a set of People (User) with",
        "  a Status is Verified or Pending",
        "an optional Featured User",
        "a Verified User is Featured",
        "a Pinned Item is Visible",
        "a set of Pinned Items",
        "a set of Visible Items",
    ]));
    assert_eq!(kinds(&reading), []);
    assert_eq!(
        reading.schema.unwrap().containments,
        [
            containment("People", Some("Trusted"), "Verified"),
            containment("People", Some("Featured"), "Trusted"),
            containment("People", Some("Verified"), "Featured"),
            containment("Items", Some("Pinned"), "Visible"),
        ]
    );
}

#[test]
fn containment_rejects_invalid_subjects_and_targets_outside_the_subject_set() {
    let reading = read(&with_state(&[
        "a set of Users",
        "a set of Trusted Users",
        "a set of Verified Users",
        "a set of Accounts",
        "a set of Active Accounts",
        "a Limits",
        "a Trusted Verified User is Verified",
        "a Trusted Users is Verified",
        "a Limits is Verified",
        "a Active User is Verified",
        "a Trusted User is Active",
        "a User is Active",
        "a Trusted User is Verified",
    ]));
    assert_eq!(
        kinds(&reading),
        [
            Kind::ContainmentSubjectWordCount,
            Kind::ContainmentSetName,
            Kind::UnknownContainmentMember,
            Kind::UnknownContainmentSubject,
            Kind::UnknownContainmentTarget,
            Kind::UnknownContainmentTarget,
        ]
    );
    assert!(
        reading
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity == Severity::Error)
    );
    assert_eq!(
        reading.schema.unwrap().containments,
        [containment("Users", Some("Trusted"), "Verified")]
    );
}

#[test]
fn containment_with_a_member_type_warns_and_records_the_whole_set_as_subject() {
    let reading = read(&with_state(&[
        "a set of Grades with",
        "  a Status is Draft or Released",
        "a set of Grade Grades",
        "a Grade is Released",
        "a Grade Grade is Released",
    ]));
    assert_eq!(kinds(&reading), [Kind::WholeSetContainment]);
    assert_eq!(reading.diagnostics[0].severity, Severity::Warning);
    assert_eq!(reading.diagnostics[0].at.line, FIRST_STATE_LINE + 3);
    assert_eq!(
        reading.schema.unwrap().containments,
        [
            containment("Grades", None, "Released"),
            containment("Grades", Some("Grade"), "Released")
        ]
    );
}

#[test]
fn containment_subjects_using_a_set_name_suggest_the_declared_member_type() {
    let reading = read(&with_state(&[
        "a set of People (Person)",
        "a Trusted People is Verified",
        "a People is Verified",
    ]));
    assert_eq!(kinds(&reading), [Kind::ContainmentSetName; 2]);
    assert_eq!(
        reading.diagnostics[0].hint.as_deref(),
        Some("Write the member type: `a Trusted Person is Verified`.")
    );
    assert_eq!(
        reading.diagnostics[1].hint.as_deref(),
        Some("Write the member type: `a Person is Verified`.")
    );
    assert!(reading.schema.unwrap().containments.is_empty());
}

#[test]
fn reverse_containment_warns_once_when_two_subsets_of_the_same_set_become_equal() {
    let reading = read(&with_state(&[
        "a set of Users",
        "a set of Trusted Users",
        "a set of Verified Users",
        "a set of Accounts",
        "a set of Trusted Accounts",
        "a set of Verified Accounts",
        "a Trusted User is Verified",
        "a Verified Account is Trusted",
        "a Verified User is Verified",
        "a Verified User is Trusted",
        "a Trusted User is Verified",
    ]));
    assert_eq!(kinds(&reading), [Kind::EqualContainmentSubsets]);
    assert_eq!(reading.diagnostics[0].severity, Severity::Warning);
    assert_eq!(reading.diagnostics[0].at.line, FIRST_STATE_LINE + 9);
    assert_eq!(
        reading.schema.unwrap().containments,
        [
            containment("Users", Some("Trusted"), "Verified"),
            containment("Accounts", Some("Verified"), "Trusted"),
            containment("Users", Some("Verified"), "Verified"),
            containment("Users", Some("Verified"), "Trusted"),
            containment("Users", Some("Trusted"), "Verified"),
        ]
    );
}

#[test]
fn containment_skips_rejected_member_types_and_stages() {
    let reading = read(&with_state(&[
        "a set of Items (Thing)",
        "an Open Thing is Kept",
        "a Thing is Kept",
        "a set of Users with",
        "  a Status is Pending, Pending, or Verified",
        "a set of Trusted Users",
        "a Trusted User is Verified",
        "a Pending User is Trusted",
        "a User is Verified",
    ]));
    assert_eq!(
        kinds(&reading),
        [Kind::ParameterSetName, Kind::RepeatedClassificationValue]
    );
    assert!(reading.schema.unwrap().containments.is_empty());
}
