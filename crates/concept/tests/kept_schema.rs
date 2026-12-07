//! Recovered state produces the same schema as the corresponding corrected state.

mod common;

use common::{FIRST_STATE_LINE, located, with_state};
use concept::{Kind, Severity};

#[test]
fn state_errors_keep_the_corrected_schema() {
    let notes = "a set of Notes with";
    let keeper = "a set of Notes with\n  a Title";
    let users = "a set of Users";
    let trusted = "a set of Users\na set of Trusted Users";
    let verified = "a set of Users\na set of Verified Users";
    let both = "a set of Users\na set of Trusted Users\na set of Verified Users";
    let contained = "a set of Users\na set of Trusted Users\na set of Verified Users\na Trusted User is Verified";
    let status = "a set of Items with\n  a Status is Draft or Final";
    let repeat = "  a Status is Draft, Final, or Draft\n  a Phase is Ready";
    let value_list_kinds = &[
        (1, Kind::RepeatedClassificationValue),
        (2, Kind::SingleClassificationValue),
    ][..];

    let remove = |before, bad, after| (before, bad, "", after, &[][..]);
    let replace = |before, bad, corrected| (before, bad, corrected, "", &[][..]);
    let items = "a set of Pinned Items";

    // Common prefix, erroneous lines, replacement, common suffix, extra diagnostics.
    for (before, bad, replacement, after, extra) in [
        remove("", "a set of Items (Product) with\n  a Title", ""),
        remove("a Limits", "a Limits (Limit)", ""),
        remove(
            "",
            "a set of Pinned Item\na Featured Items\na set of Ready Reports",
            "",
        ),
        remove("", "a set of Trusted Verified Items", ""),
        remove(
            items,
            "a seq of Pinned Items\nan optional Pinned Item",
            "a set of Notes\na set of Pinned Notes",
        ),
        remove(
            "a set of Published Items",
            "a set of Published Items (Item)",
            "",
        ),
        remove("a Limits\na set of Notes with", "  a Limits", "  a Title"),
        remove(keeper, "  a Verified User", users),
        remove(
            keeper,
            "  a Verified User",
            "a set of Users\na set of Accounts\na set of Verified Accounts",
        ),
        remove(
            keeper,
            "  a set of People (Human)",
            "a set of People (Person)",
        ),
        replace(notes, "  an optional set of Tags", "  a set of Tags"),
        replace(
            notes,
            "  a unique entries seq of Item",
            "  an entries seq of Item",
        ),
        replace(
            notes,
            "  an items seq of Item (Other)",
            "  an items seq of Item",
        ),
        remove(
            contained,
            "a Trusted User is Verified",
            "a set of Accounts\na set of Trusted Accounts\na set of Verified Accounts\na Trusted Account is Verified\na Verified User is Trusted",
        ),
        remove(
            "",
            "a set of Items (Thing)\nan Open Thing is Kept\na Thing is Kept",
            "",
        ),
        (
            "a set of Users with",
            "  a Status is Pending, Pending, or Verified",
            "  a Status is Pending or Verified",
            "a set of Trusted Users\na Trusted User is Verified\na Pending User is Trusted",
            &[],
        ),
        replace(
            verified,
            "a User is Verified\na User is Verified",
            "a User is Verified",
        ),
        remove(trusted, "a Trusted User is Trusted", ""),
        remove(users, "a Ghost User is Missing", ""),
        remove(both, "a Ghost User is Verified", ""),
        (
            status,
            "a set of Flagged Items with\n  a Status is\n    Final or Draft",
            "a set of Flagged Items",
            "",
            &[(1, Kind::DuplicateField)],
        ),
        remove(status, "  a Status is Draft or Final", ""),
        remove(
            "a set of Notes with\n  a set of Parts with\n    a Kind is Whole or Broken",
            "  a set of Parts with\n    a Kind is Whole or Damaged\n    a Shape is Round or Square",
            "  a Shape",
        ),
        (
            "a set of Items with\n  a Title",
            &format!(
                "a seq of Items (Product) with\n{repeat}\n  a Unknown Person\n  unique unknownPerson and status"
            ),
            "",
            "a set of Notices with\n  a Status",
            value_list_kinds,
        ),
        (
            "a Settings with\n  a Title",
            &format!("an optional Settings with\n{repeat}\n  a Unknown Person"),
            "",
            "a set of Notices with\n  a Status",
            value_list_kinds,
        ),
        (
            "a set of Ready Items with\n  a Title",
            &format!("a set of Ready Items with\n{repeat}"),
            "",
            "a set of Notices with\n  a Status",
            value_list_kinds,
        ),
        (
            users,
            &format!("a set of Active Usrs with\n{repeat}"),
            "",
            "",
            value_list_kinds,
        ),
    ] {
        let read = |middle: &str| {
            let lines: Vec<_> = [before, middle, after]
                .into_iter()
                .flat_map(str::lines)
                .collect();
            concept::read(&with_state(&lines))
        };
        let clean = read(replacement);
        assert!(clean.schema.is_some());
        assert!(
            clean
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error),
            "{before}\n{replacement}\n{after}: {:?}",
            located(&clean)
        );
        let reading = read(bad);
        let first = FIRST_STATE_LINE + before.lines().count();
        assert!(
            reading
                .diagnostics
                .iter()
                .any(|d| d.severity == Severity::Error
                    && (first..first + bad.lines().count()).contains(&d.at.line)),
            "{bad}: {:?}",
            located(&reading)
        );
        for &(offset, kind) in extra {
            assert!(
                reading
                    .diagnostics
                    .iter()
                    .any(|d| d.at.line == first + offset && d.kind == kind),
                "{bad}: {:?}",
                located(&reading)
            );
        }
        assert_eq!(reading.schema, clean.schema, "{bad}");
    }
}

#[test]
fn a_duplicate_parameter_keeps_the_first_binding() {
    let clean = with_state(&[]);
    let reading = concept::read(&clean.replace("[Item]", "[Item, Item]"));
    assert_eq!(located(&reading), ["1:24 DuplicateParameter"]);
    assert_eq!(reading.schema, concept::read(&clean).schema);
}
