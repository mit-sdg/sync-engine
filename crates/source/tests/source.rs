use source::{
    Diagnostic, Indent, IndentUnit, Indentation, IndentationProblem, Position, Severity, Strings,
    lines, without_comment,
};

#[test]
fn line_numbers_and_character_columns_survive_trimming() {
    let lines: Vec<_> = lines("\u{feff}app Example\r\n\r\n  Élan  \r\n").collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].position(0), Position { line: 1, column: 1 });
    assert_eq!(lines[1].text, "");
    assert_eq!(lines[2].text, "Élan");
    assert_eq!(lines[2].position(0), Position { line: 3, column: 3 });
    assert_eq!(
        lines[2].position("É".len()),
        Position { line: 3, column: 4 }
    );
}

#[test]
fn the_first_indented_line_sets_the_unit() {
    for (prefix, unit) in [
        (" ", IndentUnit::from_spaces(1).unwrap()),
        ("   ", IndentUnit::from_spaces(3).unwrap()),
        ("        ", IndentUnit::from_spaces(8).unwrap()),
        ("\t", IndentUnit::Tab),
    ] {
        let source = format!("app Example\n{prefix}concepts\n{prefix}{prefix}Example");
        let mut indentation = Indentation::default();
        for (depth, line) in lines(&source).enumerate() {
            assert_eq!(
                indentation.measure(line, || panic!("valid indentation needs no fallback")),
                Indent {
                    depth,
                    problem: None
                }
            );
        }
        assert_eq!(indentation.unit(), Some(unit));
    }
}

#[test]
fn multiple_tabs_on_the_first_indented_line_keep_their_written_depth() {
    let mut indentation = Indentation::default();
    let first = lines("\t\t\tfirst").next().unwrap();
    assert_eq!(indentation.measure(first, || None).depth, 3);
    assert_eq!(indentation.unit(), Some(IndentUnit::Tab));
}

#[test]
fn indentation_problems_keep_recovered_depths() {
    use IndentationProblem::{InvalidCharacter, Mixed, NotMultiple, TooFar, TooLittle};

    let width = 3.try_into().unwrap();
    for (text, expected) in [
        (
            "   one\n       two\n\t   three\n\u{a0}four",
            [
                None,
                Some(NotMultiple { spaces: 7, width }),
                Some(Mixed),
                Some(InvalidCharacter),
            ],
        ),
        (
            "\tone\n\t\ttwo\n\t\t three\n\u{a0}four",
            [None, None, Some(Mixed), Some(InvalidCharacter)],
        ),
    ] {
        let mut indentation = Indentation::default();
        for ((line, problem), depth) in lines(text).zip(expected).zip([1, 2, 2, 1]) {
            assert_eq!(
                indentation.measure(line, || None),
                Indent { depth, problem }
            );
        }
    }
    assert_eq!(IndentationProblem::between(3, 1), Some(TooFar(2)));
    assert_eq!(IndentationProblem::between(0, 1), Some(TooLittle(1)));
    assert_eq!(IndentationProblem::between(1, 1), None);
}

#[test]
fn comments_start_outside_double_quoted_strings() {
    for (line, text) in [
        (r#"path = "É--/path" -- comment"#, r#"path = "É--/path""#),
        (r#"path = "\"--" -- comment"#, r#"path = "\"--""#),
        (r#"path = "\\"-- comment"#, r#"path = "\\""#),
        (r#"path = "unclosed--"#, r#"path = "unclosed--"#),
        ("-- comment", ""),
        ("concept Name", "concept Name"),
    ] {
        assert_eq!(without_comment(line, Strings::DoubleQuoted), text);
    }
    assert_eq!(
        without_comment(r#"Name " -- comment"#, Strings::None),
        r#"Name ""#
    );
}

#[test]
fn diagnostics_print_with_or_without_a_hint() {
    enum Kind {
        BadName,
    }

    let diagnostic = Diagnostic {
        kind: Kind::BadName,
        severity: Severity::Error,
        at: Position { line: 2, column: 3 },
        message: "Invalid name.".into(),
        hint: Some("Use a letter.".into()),
    };
    assert_eq!(
        diagnostic.to_string(),
        "2:3: error: Invalid name.\n  Use a letter."
    );
    let warning = Diagnostic {
        severity: Severity::Warning,
        hint: None,
        ..diagnostic
    };
    assert_eq!(warning.to_string(), "2:3: warning: Invalid name.");
}
