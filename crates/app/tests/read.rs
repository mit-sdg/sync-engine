mod common;

use std::collections::HashMap;

use app::{Binding, Kind, Name, OwnedType, Position, read};
use common::{blog_concepts, schemas};

const BLOG: &str = include_str!("../../../fixtures/apps/examples/Blog.app");

fn name(text: &str, line: usize, column: usize) -> Name {
    Name {
        text: text.into(),
        at: Position { line, column },
    }
}

#[test]
fn blog_checks_with_each_indent_unit() {
    let concepts = blog_concepts();
    let canonical = read(BLOG, &concepts).app.unwrap();
    for unit in [" ", "   ", "    ", "        ", "\t"] {
        let source = BLOG.replace("\n  ", &format!("\n{unit}"));
        let reading = read(&source, &concepts);
        assert!(
            reading.diagnostics.is_empty(),
            "{unit:?}: {:?}",
            reading.diagnostics
        );
        let mut expected = canonical.clone();
        let shift = |name: &mut Name| name.at.column = name.at.column - 2 + unit.len();
        for instance in &mut expected.instances {
            shift(&mut instance.name);
            shift(&mut instance.concept);
            for binding in &mut instance.bindings {
                shift(&mut binding.parameter);
                for ty in &mut binding.types {
                    shift(&mut ty.instance);
                    shift(&mut ty.member);
                }
            }
        }
        assert_eq!(reading.app.unwrap(), expected, "{unit:?}");
    }
}

#[test]
fn indentation_errors_keep_the_established_unit() {
    for (unit, wrong, kind) in [
        ("   ", "\t", Kind::MixedIndentation),
        ("   ", "    ", Kind::OddIndentation),
        ("   ", "         ", Kind::IndentedTooFar),
        ("\t", " ", Kind::MixedIndentation),
        ("\t", "\t ", Kind::MixedIndentation),
        ("\t", "\t\t\t", Kind::IndentedTooFar),
        ("\t", "\u{a0}", Kind::IndentationCharacter),
    ] {
        let source = format!(
            "app Blog\nconcepts\n{unit}Accounting\n{wrong}Posting [Author = Accounting.User]\n{unit}Publishing [Item = Posting.Post]"
        );
        let reading = read(&source, &blog_concepts());
        assert_eq!(
            reading.diagnostics.len(),
            1,
            "{wrong:?}: {:?}",
            reading.diagnostics
        );
        assert_eq!(reading.diagnostics[0].kind, kind);
        assert_eq!(reading.diagnostics[0].at, Position { line: 4, column: 1 });
    }
}

#[test]
fn blog_resolves_to_positioned_instances_and_owned_types() {
    let reading = read(BLOG, &blog_concepts());
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let blog = reading.app.unwrap();
    assert_eq!(blog.name, name("Blog", 1, 5));
    assert_eq!(
        blog.instances
            .iter()
            .map(|instance| instance.name.text.as_str())
            .collect::<Vec<_>>(),
        [
            "Accounting",
            "Posting",
            "Publishing",
            "Flagging",
            "Sessioning",
            "Topics",
            "Announcements"
        ]
    );

    let accounting = &blog.instances[0];
    assert_eq!(accounting.name, name("Accounting", 4, 3));
    assert_eq!(accounting.concept, accounting.name);
    assert!(accounting.bindings.is_empty());

    let posting = &blog.instances[1];
    assert_eq!(
        posting.bindings,
        [Binding {
            parameter: name("Author", 5, 12),
            types: vec![OwnedType {
                instance: name("Accounting", 5, 21),
                member: name("User", 5, 32),
                set: "Users".into(),
            }],
        }]
    );

    let flagging = &blog.instances[3];
    assert_eq!(flagging.bindings[0].parameter.text, "Reporter");
    assert_eq!(flagging.bindings[1].parameter.text, "Target");
    assert_eq!(
        flagging.bindings[1].types,
        [
            OwnedType {
                instance: name("Posting", 7, 50),
                member: name("Post", 7, 58),
                set: "Posts".into(),
            },
            OwnedType {
                instance: name("Announcements", 7, 66),
                member: name("Post", 7, 80),
                set: "Posts".into(),
            },
        ]
    );

    let topics = &blog.instances[5];
    assert_eq!(topics.concept, name("Categorizing", 9, 3));
    assert_eq!(topics.name, name("Topics", 9, 19));
    let announcements = &blog.instances[6];
    assert_eq!(announcements.concept, name("Posting", 10, 3));
    assert_eq!(announcements.name, name("Announcements", 10, 14));
}

#[test]
fn bindings_stay_in_written_order_and_can_use_an_instances_own_type() {
    let reading = read(
        "app Blog\nconcepts\n  Accounting\n  Flagging [Target = Flagging.Flag, Reporter = Accounting.User]",
        &blog_concepts(),
    );
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let app = reading.app.unwrap();
    let bindings = &app.instances[1].bindings;
    assert_eq!(bindings[0].parameter.text, "Target");
    assert_eq!(bindings[0].types[0].set, "Flags");
    assert_eq!(bindings[1].parameter.text, "Reporter");
}

#[test]
fn accepts_four_spaces_comments_crlf_and_an_owned_sequence() {
    let mut concepts = blog_concepts();
    concepts.extend(schemas([concat!(
        "concept Écriture\npurpose\n  Keep written notes.\nprinciple\n  Ari writes a note.\n",
        "state\n  a seq of Notes\nactions\n  write() : (Note)\n",
    )]));
    let reading = read(
        concat!(
            "\u{feff}-- Blog\r\n",
            "app Échos -- header\r\n",
            "concepts -- list\r\n",
            "\t-- this comment does not set the indentation\r\n",
            "    Écriture\r\n",
            "    Publishing [Item = Écriture.Note] -- instance\r\n",
        ),
        &concepts,
    );
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    let app = reading.app.unwrap();
    assert_eq!(app.name, name("Échos", 2, 5));
    let ty = &app.instances[1].bindings[0].types[0];
    assert_eq!(ty.member, name("Note", 6, 33));
    assert_eq!(ty.set, "Notes");
}

#[test]
fn only_the_effective_instance_name_is_in_scope() {
    let reading = read(
        "app Blog\nconcepts\n  Accounting as Readers\n  Posting [Author = Accounting.User]",
        &blog_concepts(),
    );
    assert!(reading.app.is_none());
    assert_eq!(reading.diagnostics.len(), 1);
    assert_eq!(reading.diagnostics[0].kind, Kind::UnknownInstance);
}

#[test]
fn accepts_only_owned_member_types() {
    let concepts = blog_concepts();
    for ty in [
        "Posting.Author",
        "Publishing.Item",
        "Publishing.Published",
        "Publishing.Status",
        "Posting.Posts",
        "Posting.Body",
        "Sessioning.Limits",
        "Accounting.Missing",
    ] {
        let source = format!(
            "app Blog\nconcepts\n  Accounting\n  Posting [Author = Accounting.User]\n  Publishing [Item = Posting.Post]\n  Sessioning [Subject = Accounting.User]\n  Categorizing [Item = {ty}]"
        );
        let reading = read(&source, &concepts);
        assert!(reading.app.is_none(), "{ty}");
        assert_eq!(
            reading.diagnostics.len(),
            1,
            "{ty}: {:?}",
            reading.diagnostics
        );
        assert_eq!(reading.diagnostics[0].kind, Kind::NotOwnedType, "{ty}");
    }
}

#[test]
fn reports_independent_errors_on_the_same_line_in_source_order() {
    let reading = read(
        "app Blog\nconcepts\n  Accounting\n  Flagging [Reporter = Accounting.Name, Target = Absent.Post]",
        &blog_concepts(),
    );
    assert!(reading.app.is_none());
    assert_eq!(
        reading
            .diagnostics
            .iter()
            .map(|d| (d.kind, d.at))
            .collect::<Vec<_>>(),
        [
            (
                Kind::NotOwnedType,
                Position {
                    line: 4,
                    column: 35
                }
            ),
            (
                Kind::UnknownInstance,
                Position {
                    line: 4,
                    column: 50
                }
            ),
        ]
    );
}

#[test]
fn missing_parameters_at_the_same_position_follow_the_concept_header() {
    let reading = read("app Blog\nconcepts\n  Flagging as Queue", &blog_concepts());
    assert!(reading.app.is_none());
    assert_eq!(reading.diagnostics.len(), 2);
    for (diagnostic, parameter) in reading.diagnostics.iter().zip(["Reporter", "Target"]) {
        assert_eq!(diagnostic.kind, Kind::MissingParameter);
        assert_eq!(
            diagnostic.at,
            Position {
                line: 3,
                column: 15
            }
        );
        assert!(diagnostic.message.contains(parameter));
    }
}

#[test]
fn reports_malformed_rows_without_secondary_errors_in_their_bindings_or_uses() {
    let reading = read(
        "app Blog\nconcepts\n  Posting as News [Author = User]\n  Publishing [Item = News.Post]\n  Accounting",
        &blog_concepts(),
    );
    assert!(reading.app.is_none());
    assert_eq!(reading.diagnostics.len(), 1);
    assert_eq!(reading.diagnostics[0].kind, Kind::MalformedInstance);
}

#[test]
fn empty_section_is_allowed_but_empty_input_is_not_an_app() {
    let concepts = HashMap::new();
    let reading = read("app Blog\nconcepts", &concepts);
    assert!(reading.diagnostics.is_empty());
    assert!(reading.app.unwrap().instances.is_empty());
    let reading = read("", &concepts);
    assert!(reading.app.is_none());
    assert_eq!(
        reading
            .diagnostics
            .iter()
            .map(|d| d.kind)
            .collect::<Vec<_>>(),
        [Kind::MissingHeader, Kind::MissingSection]
    );
}

#[test]
fn arbitrary_edits_do_not_panic() {
    let concepts = blog_concepts();
    for (index, character) in BLOG.char_indices() {
        for replacement in ["", "\0", "\n\t", "Ə\u{0301}", "[", "--"] {
            let mut source = BLOG.to_owned();
            source.replace_range(index..index + character.len_utf8(), replacement);
            read(&source, &concepts);
        }
    }
}
