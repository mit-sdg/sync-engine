//! Containment sentences and their checked rules.

mod common;

use common::{check, with_state};
use spec::read;
use spec::schema::ContainmentRule;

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
fn containment_warns_only_between_stages_of_the_same_classification() {
    let (schema, _) = check(&[
        "a set of Notes with",
        "  a flow Status is Open or Closed",
        "  a audience Visibility is Public or Hidden",
        "a Open Note is Closed",
        "a Open Note is Public",
    ]);
    assert_eq!(
        schema.containments,
        [
            containment("Notes", Some("Open"), "Closed"),
            containment("Notes", Some("Open"), "Public"),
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
    assert_eq!(
        reading.schema.unwrap().containments,
        [
            containment("Grades", None, "Released"),
            containment("Grades", Some("Grade"), "Released")
        ]
    );
}

#[test]
fn lines_under_containment_are_moved_and_checked() {
    let (schema, _) = check(&[
        "a set of Draft Items",
        "a set of Published Items",
        "a Draft Item is Published",
        "  junk here",
        "  Rule: kept",
        "  a Bad Unknown Type",
    ]);
    assert_eq!(schema.containments.len(), 1);
    assert_eq!(schema.rules, ["kept"]);
}

#[test]
fn containment_recovery_keeps_only_resolved_distinct_rules() {
    let users = "a set of Users";
    let trusted_users = "a set of Trusted Users";
    let verified_users = "a set of Verified Users";
    let verify_trusted = "a Trusted User is Verified";
    let trusted = containment("Users", Some("Trusted"), "Verified");
    for (lines, kept) in [
        (
            &[
                users,
                trusted_users,
                verified_users,
                "a set of Accounts",
                "a set of Trusted Accounts",
                "a set of Verified Accounts",
                verify_trusted,
                "a Verified Account is Trusted",
                "a Verified User is Trusted",
            ][..],
            vec![
                trusted.clone(),
                containment("Accounts", Some("Verified"), "Trusted"),
                containment("Users", Some("Verified"), "Trusted"),
            ],
        ),
        (
            &[
                "a set of Items (Thing)",
                "an Open Thing is Kept",
                "a Thing is Kept",
            ],
            vec![],
        ),
        (
            &[
                "a set of Users with",
                "  a Status is Pending, Pending, or Verified",
                trusted_users,
                verify_trusted,
                "a Pending User is Trusted",
            ],
            vec![
                trusted.clone(),
                containment("Users", Some("Pending"), "Trusted"),
            ],
        ),
        (
            &[
                users,
                trusted_users,
                verified_users,
                verify_trusted,
                verify_trusted,
            ],
            vec![trusted.clone()],
        ),
        (
            &[
                users,
                verified_users,
                "a User is Verified",
                "a User is Verified",
            ],
            vec![containment("Users", None, "Verified")],
        ),
        (&[users, trusted_users, "a Trusted User is Trusted"], vec![]),
        (&[users, "a Ghost User is Missing"], vec![]),
        (&[users, verified_users, "a Ghost User is Verified"], vec![]),
    ] {
        let reading = read(&with_state(lines));
        assert_eq!(reading.schema.unwrap().containments, kept, "{lines:?}");
    }
}
