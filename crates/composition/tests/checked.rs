mod common;

use std::fs;

use composition::{Kind, Severity, checked::*};

fn checked(files: &[&str], extra_schema: bool) -> composition::Checking {
    let (app, schemas) = common::blog(extra_schema);
    let written: Vec<_> = files
        .iter()
        .map(|text| {
            let reading = composition::read(text);
            assert!(reading.diagnostics.is_empty(), "{:#?}", reading.diagnostics);
            reading.composition
        })
        .collect();
    composition::check(&written, &app, &schemas)
}

#[test]
fn blog_files_check_together() {
    let dir = common::root().join("fixtures/compositions/examples/blog");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "composition"))
        .collect();
    files.sort();
    let texts: Vec<_> = files
        .iter()
        .map(|file| fs::read_to_string(file).unwrap())
        .collect();
    let texts: Vec<_> = texts.iter().map(String::as_str).collect();
    let result = checked(&texts, false);
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    let program = result.composition.unwrap();
    let snapshot = dir.join("flow-tree.expected");
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(&snapshot, &program.flow_tree).unwrap();
    } else {
        assert_eq!(program.flow_tree, fs::read_to_string(&snapshot).unwrap());
    }
    assert!(!program.ordering.is_empty());
    assert_eq!(program.declarations.len(), 24);
    let declaration = program
        .declarations
        .iter()
        .find(|d| d.name == "publish")
        .unwrap();
    let Body::Request(request) = &declaration.body else {
        panic!()
    };
    assert_eq!(request.address, "/posts/publish");
    let Type::Identity(origins) = &program.types[request.inputs[1].local.value.ty.0] else {
        panic!()
    };
    assert_eq!(origins[0].instance, "Posting");
    let codes: Vec<_> = request
        .errors
        .iter()
        .map(|code| code.code.as_str())
        .collect();
    assert_eq!(
        codes,
        [
            "BadInput",
            "NotSignedIn",
            "PostMissing",
            "Forbidden",
            "AlreadyPublished"
        ]
    );
}

#[test]
fn wire_shapes_keep_names_and_join_missing_answers() {
    let result = checked(
        &["\
request maybeEmail(entry: Probing.Entry, include: Boolean)
  if include
    answer (email: Probing.emailOf(entry), entry)
  else
    answer (entry, email: none)
request entries()
  answer Probing.entries()
"],
        true,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    let program = result.composition.unwrap();
    let Body::Request(request) = &program.declarations[0].body else {
        panic!()
    };
    let Type::Row {
        fields,
        source: RowSource::Fields,
    } = &program.types[request.answer.unwrap().ty.0]
    else {
        panic!()
    };
    assert_eq!(fields[0].name, "email");
    assert_eq!(fields[0].value.presence, Presence::MaybeMissing);
    assert_eq!(
        program.types[fields[0].value.ty.0],
        Type::Value("Email".into())
    );
    assert_eq!(fields[1].name, "entry");
    assert_eq!(request.errors[1].code, "EntryNotFound");
    assert!(matches!(
        request.errors[1].origin,
        ErrorOrigin::NotFound(..)
    ));
    let Body::Request(request) = &program.declarations[1].body else {
        panic!()
    };
    assert!(matches!(
        program.types[request.answer.unwrap().ty.0],
        Type::List { .. }
    ));
}

#[test]
fn guarded_queries_lose_the_not_found_effect_but_keep_boundary_checks() {
    let result = checked(
        &[
            "\
request guarded(entry)
  check entry in Probing.Entries and Probing.isKnown(entry) otherwise UnknownEntry
  Probing.touch(entry)
  answer ()
request unguarded(entry)
  check known(entry) otherwise UnknownEntry
  answer ()
",
            "\
view known(entry)
  Probing.isKnown(entry)
",
        ],
        true,
    );
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|d| (d.file, d.diagnostic.kind, d.diagnostic.severity))
            .collect::<Vec<_>>(),
        [
            (0, Kind::ConditionNotFound, Severity::Warning),
            (1, Kind::ConditionNotFound, Severity::Warning),
        ]
    );
    let program = result.composition.unwrap();
    let Body::Request(guarded) = &program.declarations[0].body else {
        panic!()
    };
    assert!(!guarded.errors.iter().any(|e| e.code == "EntryNotFound"));
    let StepForm::Call(touch) = &guarded.steps[1].form else {
        panic!()
    };
    let Expression::Call(touch) = &touch.form else {
        panic!()
    };
    assert_eq!(touch.membership_checks[0].code, "EntryNotFound");
    let Body::Request(unguarded) = &program.declarations[1].body else {
        panic!()
    };
    let origin = unguarded
        .errors
        .iter()
        .find(|e| e.code == "EntryNotFound")
        .unwrap();
    assert_eq!(origin.site.file, 1);
}

#[test]
fn inference_intersects_compatible_identity_uses() {
    let result = checked(
        &["\
request flagAndEdit(post, reporter)
  Flagging.flag(reporter, target: post, reason: \"test\")
  Posting.edit(post, body: \"corrected\")
  answer (post)
"],
        false,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    let program = result.composition.unwrap();
    let Body::Request(request) = &program.declarations[0].body else {
        panic!()
    };
    let Type::Identity(kinds) = &program.types[request.inputs[0].local.value.ty.0] else {
        panic!()
    };
    assert_eq!(kinds.len(), 1);
    assert_eq!(kinds[0].instance, "Posting");
}

#[test]
fn narrowed_use_does_not_shrink_the_wire_union() {
    let result = checked(
        &[r#"
request flagAndMaybeEdit(target, reporter)
  if target is a Posting.Post
    Posting.edit(post: target, body: "corrected")
  Flagging.flag(reporter, target, reason: "test")
  answer (target)
"#],
        false,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    let program = result.composition.unwrap();
    let Body::Request(request) = &program.declarations[0].body else {
        panic!()
    };
    let Type::Identity(kinds) = &program.types[request.inputs[0].local.value.ty.0] else {
        panic!()
    };
    assert_eq!(
        kinds
            .iter()
            .map(|k| k.instance.as_str())
            .collect::<Vec<_>>(),
        ["Posting", "Announcements"]
    );
    let StepForm::If { branches, .. } = &request.steps[0].form else {
        panic!()
    };
    let StepForm::Call(call) = &branches[0].body[0].form else {
        panic!()
    };
    let Expression::Call(call) = &call.form else {
        panic!()
    };
    let Type::Identity(kinds) = &program.types[call.arguments[0].value.value.ty.0] else {
        panic!()
    };
    assert_eq!(kinds.len(), 1);
}

#[test]
fn missing_rows_columns_and_parts_have_distinct_dispositions() {
    let result = checked(
        &[r#"
view includeEmail(entry: Probing.Entry) : (optional email)
  include email from Probing.emailOf(entry)

view maybeKnown(optional entry: Probing.Entry) : (optional known)
  known = Probing.isKnown(entry)

request replaceEmail(entry: Probing.Entry, optional limit: Count)
  row = Probing.entry(entry) otherwise none
  check no limit or limit > 0 otherwise Nonpositive
  check exists row.email and row.email is not "old" otherwise InvalidEmail
  Probing.set(entry, row.email)
    on EntryNotFound: fail Hidden
  Probing.add(email: none)
    on Rejected: ignore
  answer (email: row.email)
"#],
        true,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    let program = result.composition.unwrap();
    let Body::View(view) = &program.declarations[0].body else {
        panic!()
    };
    let ViewBody::Facts(rows) = &view.body else {
        panic!()
    };
    let ViewLine::Fact(fact) = &rows.lines[0] else {
        panic!()
    };
    let FactForm::Bind(bind) = &fact.form else {
        panic!()
    };
    assert_eq!(bind.pattern[0].field.as_deref(), Some("email"));
    assert_eq!(bind.pattern[0].missing, Missing::Keep);
    let Body::View(view) = &program.declarations[1].body else {
        panic!()
    };
    let ViewBody::Facts(rows) = &view.body else {
        panic!()
    };
    let ViewLine::Fact(fact) = &rows.lines[0] else {
        panic!()
    };
    let FactForm::Bind(bind) = &fact.form else {
        panic!()
    };
    let Expression::Call(call) = &bind.value.form else {
        panic!()
    };
    assert_eq!(call.skip_on_missing, ["entry"]);
    let Body::Request(request) = &program.declarations[2].body else {
        panic!()
    };
    let StepForm::Bind(bind) = &request.steps[0].form else {
        panic!()
    };
    assert_eq!(bind.pattern[0].local.value.presence, Presence::MaybeMissing);
    let Type::Row { fields, .. } = &program.types[request.answer.unwrap().ty.0] else {
        panic!()
    };
    assert_eq!(fields[0].value.presence, Presence::Present);
    assert_eq!(
        request
            .errors
            .iter()
            .map(|e| e.code.as_str())
            .collect::<Vec<_>>(),
        ["BadInput", "Nonpositive", "InvalidEmail", "Hidden"]
    );
}

#[test]
fn negation_cannot_turn_missing_comparison_operands_into_a_match() {
    let result = checked(
        &[r#"
request tests(optional post: Posting.Post, other: Posting.Post)
  check not (post is other) otherwise Invalid
  check not (post in [other]) otherwise Invalid
  check post < other otherwise Invalid
  answer ()
"#],
        false,
    );
    assert!(result.composition.is_none());
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|d| d.diagnostic.kind)
            .collect::<Vec<_>>(),
        [Kind::MissingComparison; 3]
    );
}

#[test]
fn checked_output_is_repeatable() {
    let files = [
        "constant allowed = [Draft, Archived]\n",
        "view ready(post)\n  Publishing.status(item: post) in allowed\n",
    ];
    let first = checked(&files, false);
    let second = checked(&files, false);
    assert!(first.diagnostics.is_empty(), "{:?}", first.diagnostics);
    assert!(first.composition.is_some());
    assert_eq!(first.diagnostics, second.diagnostics);
    assert_eq!(first.composition, second.composition);
}

#[test]
fn a_long_negation_chain_stays_one_checked_expression() {
    let text = format!(
        "request manyNots()\n  check {}true otherwise False\n  answer ()\n",
        "not ".repeat(2048)
    );
    let result = checked(&[&text], false);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let program = result.composition.unwrap();
    let Body::Request(request) = &program.declarations[0].body else {
        panic!()
    };
    let StepForm::Check { condition, .. } = &request.steps[0].form else {
        panic!()
    };
    assert!(matches!(
        condition.form,
        Expression::Not { count: 2048, .. }
    ));
}

#[test]
fn no_rejects_a_total_query_even_with_an_optional_column() {
    let result = checked(
        &[r#"
request totalQuery(entry: Probing.Entry)
  check entry in Probing.Entries and no Probing.emailOf(entry) otherwise TooEarly
  answer ()
"#],
        true,
    );
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|d| d.diagnostic.kind)
            .collect::<Vec<_>>(),
        [Kind::PresenceTest]
    );
}

#[test]
fn answer_field_shorthand_uses_the_last_field_name() {
    let result = checked(
        &["request project(entry: Probing.Entry)
  account = Probing.entry(entry) otherwise UnknownEntry
  answer (account.email, account.entry, requested: entry)
"],
        true,
    );
    assert!(result.diagnostics.is_empty(), "{:#?}", result.diagnostics);
    let program = result.composition.unwrap();
    let Body::Request(request) = &program.declarations[0].body else {
        panic!()
    };
    let Type::Row { fields, .. } = &program.types[request.answer.unwrap().ty.0] else {
        panic!()
    };
    assert_eq!(
        fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        ["email", "entry", "requested"]
    );
}

#[test]
fn request_addresses_are_unique_after_decoding_and_defaulting() {
    let result = checked(
        &[
            "request first() at \"/same\"\n  answer ()\nrequest ordinary()\n  answer ()\n",
            r#"request second() at "/\same"
  answer ()
request third() at "ordinary"
  answer ()
request separate() at "/other"
  answer ()
"#,
        ],
        false,
    );
    assert!(result.composition.is_none());
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|item| item.diagnostic.kind)
            .collect::<Vec<_>>(),
        [Kind::DuplicateAddress, Kind::DuplicateAddress]
    );
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|item| (item.file, item.diagnostic.at.line))
            .collect::<Vec<_>>(),
        [(1, 1), (1, 3)]
    );
}
