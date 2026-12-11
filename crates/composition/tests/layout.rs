mod common;

use composition::{
    Kind,
    checked::{Composition, Site},
};

const BLOG: [&str; 3] = [
    include_str!("../../../fixtures/compositions/examples/blog/reactions.composition"),
    include_str!("../../../fixtures/compositions/examples/blog/requests.composition"),
    include_str!("../../../fixtures/compositions/examples/blog/views.composition"),
];

fn checked_blog(texts: [&str; 3]) -> Composition {
    let written = texts.map(|source| {
        let reading = composition::read(source);
        assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
        reading.composition
    });
    let (app, schemas) = common::blog(false);
    let checking = composition::check(&written, &app, &schemas);
    assert!(
        checking.diagnostics.is_empty(),
        "{:?}",
        checking.diagnostics
    );
    checking.composition.unwrap()
}

#[test]
fn blog_checks_with_each_indent_unit() {
    let canonical = checked_blog(BLOG);
    for unit in [" ", "   ", "    ", "        ", "\t"] {
        let texts = BLOG.map(|source| {
            source
                .lines()
                .map(|line| {
                    let text = line.trim_start_matches(' ');
                    let depth = (line.len() - text.len()) / 2;
                    format!("{}{text}", unit.repeat(depth))
                })
                .collect::<Vec<_>>()
                .join("\n")
        });
        let checked = checked_blog(texts.each_ref().map(String::as_str));
        assert_eq!(checked.types, canonical.types, "{unit:?}");
        let shift = |site: &mut Site| {
            let line = BLOG[site.file].lines().nth(site.at.line - 1).unwrap();
            let spaces = line.len() - line.trim_start_matches(' ').len();
            site.at.column = site.at.column - spaces + (spaces / 2) * unit.len();
        };
        let mut expected_ordering = canonical.ordering.clone();
        for ordering in &mut expected_ordering {
            shift(&mut ordering.site);
        }
        assert_eq!(checked.ordering, expected_ordering, "{unit:?}");
        let mut expected_graph = canonical.graph.clone();
        for body in &mut expected_graph.bodies {
            for call in &mut body.calls {
                shift(&mut call.site);
            }
        }
        assert_eq!(checked.graph, expected_graph, "{unit:?}");
    }
}

#[test]
fn indentation_errors_keep_the_established_unit() {
    for (unit, wrong, hint) in [
        ("   ", "\t\t\t", "Use either spaces or tabs consistently"),
        ("   ", "       ", "This file uses 3 spaces per level."),
        ("   ", "         ", "Move this line back"),
        ("\t", " ", "Use either spaces or tabs consistently"),
        ("\t", "\t\t ", "Use either spaces or tabs consistently"),
        ("\t", "\t\t\t", "Move this line back"),
        ("\t", "\t\t\u{a0}", "Use spaces or tabs"),
    ] {
        let source = format!(
            "request first()\n{unit}answer ()\nrequest second()\n{wrong}answer ()\nrequest third()\n{unit}answer ()"
        );
        let reading = composition::read(&source);
        assert_eq!(
            reading.diagnostics.len(),
            1,
            "{wrong:?}: {:?}",
            reading.diagnostics
        );
        let diagnostic = &reading.diagnostics[0];
        assert_eq!(diagnostic.kind, Kind::Indentation);
        assert_eq!(diagnostic.at.line, 4);
        assert!(
            diagnostic.hint.as_deref().unwrap().starts_with(hint),
            "{diagnostic:?}"
        );
    }
}

#[test]
fn an_invalid_first_indent_leaves_the_unit_for_the_next_line() {
    for unit in ["   ", "        ", "\t"] {
        let source = format!("request test()\n\u{a0}ready()\n{unit}answer ()");
        let reading = composition::read(&source);
        assert_eq!(
            reading.diagnostics.len(),
            1,
            "{unit:?}: {:?}",
            reading.diagnostics
        );
        assert_eq!(reading.diagnostics[0].kind, Kind::Indentation);
        assert_eq!(reading.diagnostics[0].at.line, 2);
        let composition::written::Form::Request(request) =
            &reading.composition.declarations[0].value
        else {
            panic!("expected a request");
        };
        assert_eq!(request.steps.len(), 2);
    }
}
