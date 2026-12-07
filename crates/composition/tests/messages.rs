use std::{fs, path::Path};

use composition::Kind;

#[test]
fn syntax_messages_match_snapshots() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../compositions/bad");
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "composition"))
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
