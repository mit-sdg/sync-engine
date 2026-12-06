//! Containment sentences and their checked rules.

mod common;

use common::{check, located, with_state};
use spec::schema::ContainmentRule;
use spec::{Severity, read};

fn containment(set: &str, subject: Option<&str>, target: &str) -> ContainmentRule {
    ContainmentRule {
        set: set.into(),
        subject: subject.map(str::to_owned),
        target: target.into(),
    }
}

#[test]
fn containment_resolves_plain_subsets_singleton_subsets_and_stages_in_source_order() {
    let (schema, diagnostics) = check(&[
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
    ]);
    assert_eq!(diagnostics, Vec::<String>::new());
    assert_eq!(
        schema.containments,
        [
            containment("People", Some("Trusted"), "Verified"),
            containment("People", Some("Featured"), "Trusted"),
            containment("People", Some("Verified"), "Featured"),
            containment("Items", Some("Pinned"), "Visible"),
        ]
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
    assert_eq!(located(&reading), ["13:5 WholeSetContainment"]);
    assert_eq!(reading.diagnostics[0].severity, Severity::Warning);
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
    assert_eq!(
        located(&reading),
        [
            "11:5 UnknownContainmentSubject",
            "11:13 ContainmentSetName",
            "11:23 UnknownContainmentTarget",
            "12:5 ContainmentSetName",
            "12:15 UnknownContainmentTarget",
        ]
    );
    assert_eq!(
        reading.diagnostics[1].hint.as_deref(),
        Some("Write the member type: `a Trusted Person is Verified`.")
    );
    assert_eq!(
        reading.diagnostics[3].hint.as_deref(),
        Some("Write the member type: `a Person is Verified`.")
    );
    assert!(reading.schema.unwrap().containments.is_empty());
}

#[test]
fn lines_under_containment_are_read_for_syntax_only() {
    let (schema, diagnostics) = check(&[
        "a set of Draft Items",
        "a set of Published Items",
        "a Draft Item is Published",
        "  junk here",
        "  Rule: discarded",
        "  a Bad Unknown Type",
    ]);
    assert_eq!(
        diagnostics,
        ["13:5 UnexpectedIndent", "13:5 UnrecognizedLine"]
    );
    assert_eq!(schema.containments.len(), 1);
    assert!(schema.rules.is_empty());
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
        "a Verified User is Trusted",
    ]));
    assert_eq!(located(&reading), ["18:3 EqualContainmentSubsets"]);
    assert_eq!(reading.diagnostics[0].severity, Severity::Warning);
    assert_eq!(
        reading.schema.unwrap().containments,
        [
            containment("Users", Some("Trusted"), "Verified"),
            containment("Accounts", Some("Verified"), "Trusted"),
            containment("Users", Some("Verified"), "Trusted"),
        ]
    );
}

#[test]
fn containment_skips_rejected_member_types() {
    let (schema, diagnostics) = check(&[
        "a set of Items (Thing)",
        "an Open Thing is Kept",
        "a Thing is Kept",
    ]);
    assert_eq!(diagnostics, ["10:12 ParameterSetName"]);
    assert!(schema.containments.is_empty());
}

#[test]
fn containment_resolves_stages_of_a_classification_with_repeated_values() {
    let (schema, diagnostics) = check(&[
        "a set of Users with",
        "  a Status is Pending, Pending, or Verified",
        "a set of Trusted Users",
        "a Trusted User is Verified",
        "a Pending User is Trusted",
    ]);
    assert_eq!(diagnostics, ["11:26 RepeatedClassificationValue"]);
    assert_eq!(
        schema.containments,
        [
            containment("Users", Some("Trusted"), "Verified"),
            containment("Users", Some("Pending"), "Trusted"),
        ]
    );
}

#[test]
fn a_repeated_containment_sentence_is_recorded_once() {
    let reading = read(&with_state(&[
        "a set of Users",
        "a set of Trusted Users",
        "a set of Verified Users",
        "a Trusted User is Verified",
        "a Trusted User is Verified",
    ]));
    assert_eq!(located(&reading), ["14:3 RepeatedContainment"]);
    assert_eq!(
        reading.schema.unwrap().containments,
        [containment("Users", Some("Trusted"), "Verified")]
    );
}

#[test]
fn repeating_whole_set_containment_does_not_repeat_its_warning() {
    let (schema, diagnostics) = check(&[
        "a set of Users",
        "a set of Verified Users",
        "a User is Verified",
        "a User is Verified",
    ]);
    assert_eq!(
        diagnostics,
        ["12:5 WholeSetContainment", "13:3 RepeatedContainment"]
    );
    assert_eq!(
        schema.containments,
        [containment("Users", None, "Verified")]
    );
}

#[test]
fn a_subset_cannot_contain_itself() {
    let reading = read(&with_state(&[
        "a set of Users",
        "a set of Trusted Users",
        "a Trusted User is Trusted",
    ]));
    assert_eq!(located(&reading), ["12:21 SelfContainment"]);
    assert!(reading.schema.unwrap().containments.is_empty());
}

#[test]
fn a_known_set_allows_both_containment_names_to_be_checked() {
    let (schema, diagnostics) = check(&["a set of Users", "a Ghost User is Missing"]);
    assert_eq!(
        diagnostics,
        [
            "11:5 UnknownContainmentSubject",
            "11:19 UnknownContainmentTarget"
        ]
    );
    assert!(schema.containments.is_empty());
}
