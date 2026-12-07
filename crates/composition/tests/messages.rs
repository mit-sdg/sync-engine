mod common;

use std::{fs, path::Path};

use composition::Kind;

#[test]
fn syntax_messages_match_snapshots() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/compositions/bad");
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "composition"))
        .filter(|path| {
            path.file_stem().is_some_and(|name| {
                !["checking", "cycle", "flow-hints"]
                    .iter()
                    .any(|checked| name == *checked)
            })
        })
        .collect();
    files.sort();
    let mut seen = Vec::new();
    for file in files {
        let diagnostics = composition::read(&fs::read_to_string(&file).unwrap()).diagnostics;
        assert!(!diagnostics.is_empty(), "{file:?}");
        let messages: Vec<_> = diagnostics
            .iter()
            .map(|d| format!("{:?} {d}", d.kind))
            .collect();
        seen.extend(diagnostics.iter().map(|d| d.kind));
        let actual = messages.join("\n") + "\n";
        let expected = file.with_extension("expected");
        if std::env::var_os("UPDATE_EXPECTED").is_some() {
            fs::write(&expected, &actual).unwrap();
        } else {
            assert_eq!(actual, fs::read_to_string(&expected).unwrap(), "{file:?}");
        }
    }
    for kind in [
        Kind::Indentation,
        Kind::Nesting,
        Kind::Declaration,
        Kind::ReactionSection,
        Kind::SectionOrder,
        Kind::MissingTrigger,
        Kind::Trigger,
        Kind::MissingThen,
        Kind::MissingBody,
        Kind::UnexpectedBody,
        Kind::Fact,
        Kind::ViewLine,
        Kind::ViewTail,
        Kind::RepeatedViewClause,
        Kind::CodeViewType,
        Kind::Step,
        Kind::ElseWithoutIf,
        Kind::Handler,
        Kind::HandlerWithoutStep,
    ] {
        assert!(seen.contains(&kind), "missing snapshot for {kind:?}");
    }
}

#[test]
fn checking_messages_match_snapshot() {
    let file = common::root().join("fixtures/compositions/bad/checking.composition");
    let input = fs::read_to_string(&file).unwrap();
    let reading = composition::read(&input);
    assert!(reading.diagnostics.is_empty(), "{:#?}", reading.diagnostics);
    let (app, schemas) = common::blog(true);
    let checking = composition::check(&[reading.composition], &app, &schemas);
    assert!(checking.composition.is_none());
    let kinds = [
        Kind::DuplicateDeclaration,
        Kind::DuplicateBinding,
        Kind::UnknownName,
        Kind::UnknownInstance,
        Kind::UnknownCall,
        Kind::UnknownType,
        Kind::CannotInfer,
        Kind::TypeMismatch,
        Kind::ClassificationValue,
        Kind::ActionInRead,
        Kind::ExpectedAction,
        Kind::UnknownPart,
        Kind::DuplicatePart,
        Kind::MissingPart,
        Kind::UnlabelledArgument,
        Kind::MissingArgument,
        Kind::SkippedManyCall,
        Kind::ExpectedList,
        Kind::ExpectedCondition,
        Kind::UnknownField,
        Kind::RowPattern,
        Kind::ActionRow,
        Kind::NoValue,
        Kind::UnknownOwnedSet,
        Kind::KindTest,
        Kind::UnorderedType,
        Kind::MissingComparison,
        Kind::CompareNone,
        Kind::PresenceTest,
        Kind::MissingOtherwise,
        Kind::UnexpectedOtherwise,
        Kind::ExpectedLookup,
        Kind::RequestOnly,
        Kind::MissingExit,
        Kind::AfterExit,
        Kind::AnswerShape,
        Kind::AnswerLookup,
        Kind::AnswerCall,
        Kind::HandlerCall,
        Kind::UnknownRefusal,
        Kind::RepeatedHandler,
        Kind::IgnoredOutput,
        Kind::HandlerBinding,
        Kind::TriggerAction,
        Kind::TriggerBindings,
        Kind::TotalView,
        Kind::MissingViewField,
        Kind::OptionalViewField,
        Kind::NestedViewField,
        Kind::DuplicateRead,
        Kind::ConditionNotFound,
        Kind::RecursiveView,
        Kind::InvalidDefault,
        Kind::MissingComputationOutput,
    ];
    let marked: Vec<_> = input
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let (_, marker) = line.split_once(" -- ")?;
            Some((index + 1, marker.to_owned()))
        })
        .collect();
    let found: Vec<_> = checking
        .diagnostics
        .iter()
        .map(|d| {
            assert_eq!(d.file, 0);
            assert!(d.diagnostic.hint.is_some());
            (d.diagnostic.at.line, format!("{:?}", d.diagnostic.kind))
        })
        .collect();
    let actual = checking
        .diagnostics
        .iter()
        .map(|d| {
            let d = &d.diagnostic;
            format!("{:?} {d}\n", d.kind)
        })
        .collect::<String>();
    assert_eq!(found, marked, "{actual}");
    for kind in kinds {
        assert_eq!(
            checking
                .diagnostics
                .iter()
                .filter(|d| d.diagnostic.kind == kind)
                .count(),
            1,
            "{kind:?}"
        );
    }
    let expected = file.with_extension("expected");
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(&expected, &actual).unwrap();
    } else {
        assert_eq!(actual, fs::read_to_string(&expected).unwrap());
    }
}

#[test]
fn flow_messages_match_snapshots() {
    for (name, kinds, succeeds) in [
        (
            "cycle",
            &[Kind::ReactionCycle, Kind::ReactionCycle][..],
            false,
        ),
        (
            "flow-hints",
            &[
                Kind::SiblingThenRead,
                Kind::ConditionNotFound,
                Kind::SiblingWhereRead,
                Kind::EarlierReactionWrite,
                Kind::SkippedManyCall,
            ][..],
            true,
        ),
    ] {
        let file = common::root().join(format!("fixtures/compositions/bad/{name}.composition"));
        let reading = composition::read(&fs::read_to_string(&file).unwrap());
        assert!(reading.diagnostics.is_empty(), "{:#?}", reading.diagnostics);
        let (app, schemas) = common::blog(true);
        let checking = composition::check(&[reading.composition], &app, &schemas);
        assert_eq!(
            checking.composition.is_some(),
            succeeds,
            "{:#?}",
            checking.diagnostics
        );
        assert_eq!(
            checking
                .diagnostics
                .iter()
                .map(|d| d.diagnostic.kind)
                .collect::<Vec<_>>(),
            kinds,
            "{:#?}",
            checking.diagnostics
        );
        let mut actual = checking
            .diagnostics
            .iter()
            .map(|d| format!("{:?} {}\n", d.diagnostic.kind, d.diagnostic))
            .collect::<String>();
        if let Some(program) = checking.composition {
            for flow in program.flow_tree.trim_end().split("\n\n") {
                let Some((body, notes)) = flow.split_once("\n  unchecked client identities\n")
                else {
                    continue;
                };
                let request = body.lines().next().unwrap();
                actual.push_str(&format!("\n{request}\n  unchecked client identities\n"));
                for line in notes.lines().take_while(|line| line.starts_with("    ")) {
                    actual.push_str(line);
                    actual.push('\n');
                }
            }
        }
        let expected = file.with_extension("expected");
        if std::env::var_os("UPDATE_EXPECTED").is_some() {
            fs::write(&expected, actual).unwrap();
        } else {
            assert_eq!(actual, fs::read_to_string(&expected).unwrap());
        }
    }
}

#[test]
fn an_unclosed_call_does_not_hide_the_next_declaration() {
    let text = "request broken()\n  A.find(\n  answer ()\nconstant wrong = name\nconstant intact = Draft\n";
    let result = composition::read(text);
    let errors: Vec<_> = result.diagnostics.iter().map(|d| d.kind).collect();
    assert_eq!(errors, [Kind::Step, Kind::Declaration]);
    assert_eq!(result.composition.declarations.len(), 2);
    assert_eq!(result.composition.declarations[1].at.line, 5);
}

#[test]
fn other_line_forms_do_not_make_an_unclosed_string_valid() {
    let text = "request example()\n  answer (text: \"line one\n  or two\")\n  answer ()\n";
    assert!(!composition::read(text).diagnostics.is_empty());
}

#[test]
fn incomplete_and_undecided_forms_are_syntax_errors() {
    for text in [
        "reaction Mixed\n  when started or App.write()\n  then App.write()\n",
        "reaction AfterStartup\n  after started\n  then App.write()\n",
        "request wrong()\n  check predicate() otherwise none\n  answer ()\n",
        "request wrong()\n  answer input.field\n",
        "request wrong()\n  App.write (item)\n  answer ()\n",
        "view mixed(item: App.Item)\n  reads App\n  App.ready(item)\n",
        "computation inferred(item) : (answer: Count)\n",
        "computation multiple(item: App.Item) : many (answer: Count)\n",
        "constant computed = [1, App.value()]\n",
    ] {
        assert!(!composition::read(text).diagnostics.is_empty(), "{text}");
    }
}
