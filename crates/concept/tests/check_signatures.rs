//! Checked actions and queries, and their source positions.

mod common;

use common::located;
use concept::{
    Position,
    schema::{Part, Refusal, Type},
    written::{Count, QueryShape},
};

const SOURCE: &str = "\
concept Example [Item, Option]
purpose
principle
state
  a set of Notes with
    a Title
    a Status that is Draft or Published
actions
  record (Item, label: Caption, optional Note, chosen: set of Option) : (queued: seq of Note, Status, Receipt)
    A note -- even a draft -- is recorded.
    -- Its original title is kept.
    refuses NotReady when the item is not ready -- even if it was ready earlier
    refuses NotAllowed -- comment about the code
    Refused items are archived.
  revise (Note) : (Note)
    refuses NotReady
queries
  status (Note) : (optional Status)
  latest (Item) : optional(Note)
    whereupon the caller may display it
  scored () : many(Note, Score)
";

fn part(name: &str, count: Count, ty: Type) -> Part {
    Part {
        name: name.into(),
        count,
        ty,
    }
}

fn member(set: &str) -> Type {
    Type::Member { set: set.into() }
}

#[test]
fn signatures_resolve_types_names_and_counts() {
    let reading = concept::read(SOURCE);
    assert!(reading.diagnostics.is_empty(), "{:?}", located(&reading));
    let schema = reading.schema.unwrap();
    let record = &schema.actions[0];
    assert_eq!(record.name, "record");
    assert_eq!(
        record.inputs,
        [
            part("item", Count::One, member("Items")),
            part("label", Count::One, Type::Value("Caption".into())),
            part("note", Count::Optional, member("Notes")),
            part("chosen", Count::Set, member("Options")),
        ]
    );
    assert_eq!(
        record.outputs,
        [
            part("queued", Count::Seq, member("Notes")),
            part("status", Count::One, Type::Classification("Status".into())),
            part("receipt", Count::One, Type::Value("Receipt".into())),
        ]
    );
    assert_eq!(
        record.refusals,
        [
            Refusal {
                code: "NotReady".into(),
                when: Some("the item is not ready -- even if it was ready earlier".into())
            },
            Refusal {
                code: "NotAllowed".into(),
                when: None
            },
        ]
    );
    assert_eq!(
        record.prose,
        [
            "A note -- even a draft -- is recorded.",
            "-- Its original title is kept.",
            "Refused items are archived."
        ]
    );
    let revise = &schema.actions[1];
    assert_eq!(revise.inputs, revise.outputs);
    assert_eq!(revise.refusals[0].code, "NotReady");
    assert_eq!(schema.value_types, ["Title", "Caption", "Receipt", "Score"]);

    let [status, latest, scored] = schema.queries.as_slice() else {
        panic!("three queries")
    };
    assert_eq!(status.shape, QueryShape::One);
    assert_eq!(
        status.outputs,
        [part(
            "status",
            Count::Optional,
            Type::Classification("Status".into())
        )]
    );
    assert_eq!(latest.shape, QueryShape::Optional);
    assert_eq!(latest.inputs, [part("item", Count::One, member("Items"))]);
    assert_eq!(latest.outputs, [part("note", Count::One, member("Notes"))]);
    assert_eq!(latest.prose, ["whereupon the caller may display it"]);
    assert_eq!(scored.shape, QueryShape::Many);
    assert_eq!(
        scored.outputs,
        [
            part("note", Count::One, member("Notes")),
            part("score", Count::One, Type::Value("Score".into()))
        ]
    );
}

#[test]
fn signature_names_types_refusals_and_prose_have_written_positions() {
    let source = "\
concept Example
purpose
principle
state
actions
  ölç (Ədəd, ikinci: Ədəd)
    refuses Olmaz when boşdur
    Heç nə dəyişmir.
queries
  bax () : many (Ədəd)
";
    let reading = concept::read(source);
    assert!(reading.diagnostics.is_empty(), "{:?}", located(&reading));
    let concept = reading.concept.unwrap();
    let action = &concept.actions[0];
    assert_eq!(action.name.text, "ölç");
    assert_eq!(action.name.at, Position { line: 6, column: 3 });
    assert_eq!(
        action.inputs[0].words[0].at,
        Position { line: 6, column: 9 }
    );
    assert!(action.inputs[0].name.is_none());
    let second = action.inputs[1].name.as_ref().unwrap();
    assert_eq!(second.text, "ikinci");
    assert_eq!(
        second.at,
        Position {
            line: 6,
            column: 15
        }
    );
    let refusal = &action.refusals[0];
    assert_eq!(
        refusal.code.at,
        Position {
            line: 7,
            column: 13
        }
    );
    assert_eq!(
        refusal.when.as_ref().unwrap().at,
        Position {
            line: 7,
            column: 24
        }
    );
    assert_eq!(action.prose[0].at, Position { line: 8, column: 5 });
    let outputs = concept.queries.as_ref().unwrap()[0]
        .outputs
        .as_ref()
        .unwrap();
    assert_eq!(outputs.shape, QueryShape::Many);
    assert_eq!(
        outputs.parts[0].words[0].at,
        Position {
            line: 10,
            column: 18
        }
    );
}

#[test]
fn queries_require_nonempty_outputs_in_every_shape() {
    for suffix in ["", " : ()", " : optional ()", " : many ()"] {
        let source = format!(
            "concept Example\npurpose\nprinciple\nstate\nactions\nqueries\n  find (){suffix}\n"
        );
        let reading = concept::read(&source);
        assert_eq!(located(&reading), ["7:3 QueryNeedsOutputs"]);
        assert!(reading.schema.unwrap().queries.is_empty());
    }
}

#[test]
fn an_out_of_order_query_still_owns_its_name_before_a_later_action() {
    let source = "concept Example\npurpose\nprinciple\nstate\nqueries\n  find () : (Item)\nactions\n  find ()\n";
    let reading = concept::read(source);
    assert_eq!(
        located(&reading),
        ["7:1 SectionOutOfOrder", "8:3 DuplicateSignature"]
    );
    let schema = reading.schema.unwrap();
    assert!(schema.actions.is_empty());
    assert_eq!(schema.queries[0].name, "find");
}

#[test]
fn bad_signatures_do_not_hide_mistakes_under_them_or_absorb_the_next_signature() {
    let source = "\
concept Example
purpose
principle
state
actions
  ???
    where the item exists
    refuses Broken when
    refuses lowercase
  publish ()
";
    let reading = concept::read(source);
    assert_eq!(
        located(&reading),
        [
            "6:3 MalformedSignature",
            "7:5 ReservedWhere",
            "8:5 MalformedRefusal",
            "9:13 RefusalCodeCase"
        ]
    );
    assert_eq!(reading.schema.unwrap().actions[0].name, "publish");
}

#[test]
fn unreadable_header_does_not_hide_independent_checking_errors() {
    let source = "\
concept example
purpose
principle
state
  a set of Ready Things
actions
  Bad ()
    refuses lowercase
queries
  get ()
";
    let reading = concept::read(source);
    assert!(reading.concept.is_none());
    assert!(reading.schema.is_none());
    assert_eq!(
        located(&reading),
        [
            "1:1 MalformedHeader",
            "5:18 UnknownSubsetSet",
            "7:3 SignatureNameCase",
            "8:13 RefusalCodeCase",
            "10:3 QueryNeedsOutputs"
        ]
    );
}

#[test]
fn discarded_signatures_and_parts_do_not_register_value_types() {
    let source = "\
concept Example [Target]
purpose
principle
state
  a Settings
actions
  Bad (Unused) : (Unseen)
  use (x: Target, x: Ghost) : (Receipt)
  use (Stray)
queries
  lookup (Phantom)
  broken (Missed) : (Settings)
";
    let schema = concept::read(source).schema.unwrap();
    assert_eq!(schema.value_types, ["Receipt"]);
    assert_eq!(
        schema.actions[0].inputs,
        [part("x", Count::One, member("Targets"))]
    );
    assert!(schema.queries.is_empty());
}

#[test]
fn refusal_keyword_repairs_keep_the_written_code_and_when_positions() {
    for word in ["Refuses", "refuse"] {
        let source = format!(
            "concept Example\npurpose\nprinciple\nstate\nactions\n  draft ()\n    {word} Gone when the item -- now gone -- was removed\n"
        );
        let reading = concept::read(&source);
        assert_eq!(located(&reading), ["7:5 MalformedRefusal"]);
        let concept = reading.concept.unwrap();
        let refusal = &concept.actions[0].refusals[0];
        assert_eq!(refusal.at, Position { line: 7, column: 5 });
        assert_eq!(refusal.code.at.column, 6 + word.len());
        let when = refusal.when.as_ref().unwrap();
        assert_eq!(when.at.column, 16 + word.len());
        assert_eq!(when.text, "the item -- now gone -- was removed");
    }
}
