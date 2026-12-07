//! Diagnostic kinds, severity, and wording.

use crate::problem::{
    ContainmentSpelling, Edit, ProblemKind, SubsetSpelling, ValueTypeNameUse, ValueTypeSite,
};
use crate::schema::Owner;
use crate::written::Collection;
use crate::{Diagnostic, Kind, Position, Severity};

macro_rules! messages {
    ($at:expr, $what:expr; $( $name:ident $(($($arg:ident),*))? $(as $kind:ident)? => $text:expr, )*) => {
        match $what {
            $(ProblemKind::$name $(($($arg),*))? => {
                let (severity, message, hint) = $text;
                Diagnostic { kind: messages!(@kind $name $($kind)?), at: $at, severity, message, hint }
            })*
        }
    };
    (@kind $name:ident $kind:ident) => { Kind::$kind };
    (@kind $name:ident) => { Kind::$name };
}

pub(super) fn diagnostic(at: Position, what: ProblemKind, member_hint: Option<&str>) -> Diagnostic {
    messages! { at, what;
        DuplicateParameter(name) => error(
            format!("The parameter `{name}` appears more than once."),
            "List the parameter once in the concept header.",
        ),
        ParameterSetName(name) => error(
            format!("The name `{name}` is reserved for a parameter's set."),
            "Use the parameter as the member type, or give this set a different name.",
        ),
        DuplicateDeclaration(name) => error(
            format!("`{name}` is already declared."),
            "Merge the declarations or give this one a different name.",
        ),
        DuplicateMemberType(member) => error(
            format!("Another set already has member type `{member}`."),
            "Use one set for this member type, or give this set a different singular.",
        ),
        MissingSetSingular(name, collection) => {
            let collection = collection_keyword(collection);
            error(
                format!("The name `{name}` has no final `s` to remove."),
                match member_hint {
                    Some(member) => format!("`{member}` is used below as a member type: write `a {collection} of {name} ({member})`."),
                    None => format!("Write the member type in parentheses, as in `a {collection} of People (Person)`."),
                },
            )
        },
        SingletonSingular(name) => error(
            format!("The singleton `{name}` cannot declare a singular."),
            "Remove the name in parentheses.",
        ),
        SingletonNameCollision(name) => error(
            format!("The singleton name `{name}` is already used by a set, member type, or parameter."),
            "Give the singleton a different name.",
        ),
        SubsetWordCount => error(
            "A subset name takes one qualifier and one set or member name.",
            "Use one qualifier and write the relationship separately, as in `a Trusted User is Verified`.",
        ),
        UnknownSubsetSet(name, collection) => {
            let (form, example) = if collection {
                ("set name", "a set of Verified Users")
            } else {
                ("member type", "an optional Featured User")
            };
            error(
                format!("`{name}` is not a known {form} for this subset."),
                format!("Use the {form} of a declared set or a parameter's set, as in `{example}`."),
            )
        },
        DuplicateSubset(qualifier, set) => error(
            format!("The subset `{qualifier} {set}` is already declared."),
            "Merge the declarations or choose a different qualifier.",
        ),
        StageDeclaration(qualifier, set) => error(
            format!("`{qualifier}` is a classification value, so its stage must be declared as a set."),
            format!("Write `a set of {qualifier} {set}` to add fields to the stage, or choose a different qualifier."),
        ),
        DuplicateField(name) => error(
            format!("The field name `{name}` is already used in this block's scope."),
            "Give this field a different name, or remove the repeated field.",
        ),
        FieldTypeWordCount => error(
            "A field type can have at most two words.",
            "Use one type name or a qualifier followed by a member type, as in `a Verified User`.",
        ),
        SingletonFieldType(name) => error(
            format!("A field cannot hold the singleton `{name}`."),
            "Use a value type or the member type of a set.",
        ),
        UnknownSubsetMember(qualifier, member, _missing) => error(
            format!("`{qualifier} {member}` does not name a member of a known subset."),
            format!("Declare that subset, or use `{member}` if the field need not require membership in it."),
        ),
        MissingCollectionSingular(plural) => error(
            format!("The collection field type `{plural}` has no final `s` to remove."),
            "Write the element type in parentheses, as in `a set of People (Person)`.",
        ),
        CollectionSingularMismatch(set, member) => error(
            format!("The member type of `{set}` is `{member}`."),
            format!("Use `({member})` or omit the name in parentheses."),
        ),
        OptionalCollection => error(
            "A collection field cannot be optional.",
            "Remove `optional`. An empty collection already means there are no elements.",
        ),
        UniqueCollection => error(
            "A collection field cannot be unique.",
            "Put the field on the element's side (`a set of Learners with an optional Team`), or use a membership set with `a unique Learner`.",
        ),
        UniqueSingletonField(name) => error(
            format!("The singleton's field `{name}` cannot be unique."),
            "Remove `unique` from the field.",
        ),
        ClassificationTypeCollision(name) => error(
            format!("The classification type `{name}` is already used by a member type, parameter, or singleton."),
            "Give the classification type a different name.",
        ),
        ClassificationValuesDiffer(name) => error(
            format!("The classification type `{name}` already has different values."),
            "Use the same values or give this classification type another name.",
        ),
        RepeatedClassificationValue(name, value) => error(
            format!("The classification `{name}` lists `{value}` more than once."),
            "List each value once.",
        ),
        SharedStageValue(value, set) => error(
            format!("Another classification already defines the stage `{value} {set}`."),
            "Give the shared value a different name in one of the classifications.",
        ),
        OwnSubsetAsStage(value, set) => error(
            format!("A classification inside `{value} {set}` cannot define that same subset as a stage."),
            "Give the stage a different name, or move the classification to the parent set.",
        ),
        StageInheritanceCycle(value, set) as OwnSubsetAsStage => error(
            format!("Defining the stage `{value} {set}` here would create a cycle in stage inheritance."),
            "Give the stage a different name, or move the classification to the parent set.",
        ),
        SubsetSingular => error(
            "A subset declaration cannot specify a singular.",
            "Remove the name in parentheses. The parent set already defines the member type.",
        ),
        NamedCollectionSingular => error(
            "A collection field with a written name cannot specify a singular in parentheses.",
            "Remove the name in parentheses and write the element type after `of`.",
        ),
        IndentedFirstLine(text) => {
            let hint = if text.split_whitespace().next() == Some("concept") {
                format!("Move `{text}` to the left margin.")
            } else {
                "Move this line to the left margin.".into()
            };
            error(
                "The first line starts at the left margin.",
                hint,
            )
        },
        TabInIndentation(unit) => error(
            "This line is indented with a tab or a non-standard space.",
            indentation_hint(unit),
        ),
        IndentationUnit(spaces) => error(
            format!("The first indented line has {spaces} spaces."),
            "Indent the first indented line with two or four spaces.",
        ),
        OddIndentation(spaces, unit) => error(
            format!("This line is indented by {spaces} spaces, which is not a whole number of levels."),
            indentation_hint(unit),
        ),
        IndentedTooFar(levels) => indentation(levels, "too far", "left"),
        IndentedTooLittle(levels) => indentation(levels, "too little", "right"),
        MissingHeader => error(
            "The file does not start with a concept header.",
            "Start with `concept Name [Parameter, ...]`, for example `concept Publishing [Item]`.",
        ),
        MalformedHeader(written) => error(
            "This is not a concept header.",
            match written {
                Some(word) => format!("Did you mean `concept` instead of `{word}`?"),
                None => "Write `concept Name` or `concept Name [Parameter, ...]`; names start with an uppercase letter.".into(),
            },
        ),
        LineOutsideSection => error(
            "This indented line comes before any section.",
            "Put it under `purpose`, `principle`, `state`, `actions`, or `queries`.",
        ),
        UnknownSection(written, suggestion) => error(
            format!("`{written}` is not a section."),
            suggestion.map_or_else(
                || "The sections are `purpose`, `principle`, `state`, `actions`, and `queries`; their content is indented.".into(),
                |section| format!("Did you mean `{section}`?"),
            ),
        ),
        IndentedSection(section) => error(
            format!("`{section}` is indented, so it reads as prose."),
            "Move the section keyword to the left margin.",
        ),
        DuplicateSection(section) => error(
            format!("The `{section}` section appears more than once."),
            "Merge the two into one section.",
        ),
        SectionOutOfOrder(section) => error(
            format!("The `{section}` section is out of order."),
            "The sections go in this order: `purpose`, `principle`, `state`, `actions`, `queries`.",
        ),
        MissingSection(section) => error(
            format!("The concept has no `{section}` section."),
            "Every concept has `purpose`, `principle`, `state`, and `actions`; only `queries` may be left out.",
        ),
        UnrecognizedLine(top_level, line) => unrecognized(top_level, line),
        MalformedSignature(edit) => error(
            "This line is not an action or query signature.",
            edit.map_or_else(|| "Write a name and its inputs in parentheses, as in `publish (Item)` or `status (Item) : optional (Status)`.".into(), |edit| edit_hint(*edit)),
        ),
        MalformedRefusal(edit) => error(
            "This line is not a refusal.",
            edit.map_or_else(|| "Write `refuses Code` or `refuses Code when ...`.".into(), |edit| edit_hint(*edit)),
        ),
        ReservedWhere => error(
            "`where` is reserved for checkable conditions.",
            "Use a prose sentence, or write `refuses Code when ...` for an action's refusal.",
        ),
        RefusalInQuery => error(
            "A query cannot refuse.",
            "Use `optional` on the query's outputs if the row can be absent.",
        ),
        ActionOutputShape => error(
            "An action has one success shape.",
            "Remove `optional` or `many` before the outputs. An individual output can be optional or a named collection.",
        ),
        EmptyActionOutputs => error(
            "This action has an empty output list.",
            "Omit `: ()` when the action has no outputs.",
        ),
        QueryNeedsOutputs => error(
            "A query must have at least one output.",
            "Write the outputs after `:`, as in `status (Item) : optional (Status)`.",
        ),
        SignatureNameCase(name) => error(
            format!("The action or query name `{name}` must start with a lowercase letter."),
            "Start the name with a lowercase letter, as in `publish`.",
        ),
        DuplicateSignature(name) => error(
            format!("The name `{name}` is already used by an action or query."),
            "Give this action or query a different name.",
        ),
        DuplicatePart(name) => error(
            format!("The part name `{name}` is already used on this side of the signature."),
            "Give the parts distinct names, as in `(from: Item, to: Item)`.",
        ),
        PartTypeWordCount => error(
            "A signature part takes one type name.",
            "Use one type name, optionally preceded by `optional`, `set of`, or `seq of`.",
        ),
        SubsetPartType(qualifier, member) => error(
            format!("A signature cannot use the subset type `{qualifier} {member}`."),
            format!("Take `{member}` and refuse in the action if the member is not in the subset. A query can return no row."),
        ),
        SingletonPartType(name) => error(
            format!("A signature cannot use the singleton `{name}` as a type."),
            "Use a value type, a set's member type, or a classification type.",
        ),
        UnnamedPartCollection(collection) => {
            let collection = collection_keyword(collection);
            error(
                format!("A `{collection} of` part must have a name."),
                format!("Write the name and element type, as in `chosen: {collection} of Option`."),
            )
        },
        RefusalCodeCase(code) => error(
            format!("The refusal code `{code}` must start with an uppercase letter."),
            "Start the code with an uppercase letter, as in `NotADraft`.",
        ),
        DuplicateRefusal(code) => error(
            format!("This action already has the refusal code `{code}`."),
            "Use each refusal code once per action.",
        ),
        MissingWith => error(
            "This line has lines indented under it, but does not end in `with`.",
            "Add `with` at the end of the line, or unindent the lines under it.",
        ),
        EmptyWith => error(
            "This line ends in `with`, but nothing is indented under it.",
            "Indent at least one field under it, or remove `with`.",
        ),
        SeqFieldBlock => error(
            "Only set fields can have a `with` block.",
            "Fields on a seq field are not available yet. To record facts per position, declare an entry set such as `a seq of Lines with` and put the fields there.",
        ),
        UnknownUniqueField(name) => error(
            format!("The field `{name}` is outside this `unique` line's scope."),
            "Use a field of this block or, for a subset, a field of its set.",
        ),
        UniqueSingletonLine => error(
            "A singleton cannot have a `unique` line in its own block.",
            "Remove the line. A singleton has at most one member.",
        ),
        RepeatedUniqueField(name) => error(
            format!("The field `{name}` appears more than once in this `unique` line."),
            "List each field once.",
        ),
        RepeatedUnique => error(
            "These fields are already made unique in this block.",
            "Keep one `unique` line or modifier for these fields.",
        ),
        OptionalUniqueField(name) => warning(
            format!("The field `{name}` is optional. Members without it never collide under this `unique` line."),
            None,
        ),
        ContainmentSubjectWordCount => error(
            "A containment subject takes a member type and at most one qualifier.",
            "Write a subject such as `Trusted User`.",
        ),
        UnknownContainmentMember(member) => error(
            format!("No set has member type `{member}`."),
            "Use the member type of a declared set or a parameter.",
        ),
        ContainmentSetName(names) => {
            let ContainmentSpelling { set, member, qualifier, target } = *names;
            let subject = match qualifier {
                Some(qualifier) => format!("{qualifier} {member}"),
                None => member.clone(),
            };
            error(
                format!("`{set}` is a set name. A containment subject uses its member type `{member}`."),
                format!("Write the member type: `a {subject} is {target}`."),
            )
        },
        UnknownContainmentSubject(qualifier, member) => error(
            format!("`{qualifier} {member}` does not name a known subset."),
            "Use a subset qualifier of the set whose member type follows it.",
        ),
        UnknownContainmentTarget(target, set) => error(
            format!("`{target}` does not name a subset of `{set}`."),
            "Use the qualifier of a subset of the subject's set.",
        ),
        SelfContainment(qualifier) => error(
            format!("This sentence contains the `{qualifier}` subset within itself."),
            "Remove this sentence or use a different target subset.",
        ),
        RepeatedContainment => error(
            "This containment sentence is already written.",
            "Remove the repeated sentence.",
        ),
        WholeSetContainment(set, target) => warning(
            format!("This sentence forces every member of `{set}` into its `{target}` subset."),
            None,
        ),
        EqualContainmentSubsets(names) => {
            let (subject, target, set) = *names;
            warning(
                format!("These containment sentences make `{subject}` and `{target}` equal subsets of `{set}`."),
                None,
            )
        },
        DisjointStageContainment(subject, target) => warning(
            format!("`{subject}` and `{target}` are stages of the same classification. This sentence makes the `{subject}` stage always empty."),
            None,
        ),
        SingleClassificationValue(classification, value) => warning(
            format!("The classification `{classification}` has only one value, `{value}`. Every member classified by it is in that stage."),
            None,
        ),
        AccidentalSubset(names) => {
            let SubsetSpelling { qualifier, base, parent, owner_set, owner, collection } = *names;
            let collection = collection_keyword(collection);
            let role = match owner {
                Owner::Concept => format!("the member type of `{owner_set}`"),
                Owner::Parameter => "a parameter".into(),
            };
            warning(
                format!("`{qualifier} {base}` declares a subset of `{parent}`. The qualifier `{qualifier}` is also {role}."),
                Some(format!("To record an amount for each pair, use a set field with a `with` block.\n    a {collection} of {owner_set} with\n      a set of {parent} with\n        an Amount\n  For a new type, write its name as one word, such as `{qualifier}{base}`.")),
            )
        },
        KeywordLikeField(name, keyword) => warning(
            format!("`{name}` is read as a field name."),
            Some(format!("Did you mean the keyword `{keyword}`?")),
        ),
        NearValueType(name, known) => warning(
            format!("`{name}` is read as a value type."),
            Some(format!("Did you mean `{known}`?")),
        ),
        ImplicitSetSingular(name, set) => {
            let (plural, member, collection) = *set;
            let collection = collection_keyword(collection);
            warning(
                format!("`{name}` is read as a value type. The member type of `{plural}` is `{member}`."),
                Some(format!("If you meant a member of `{plural}`, write `a {collection} of {plural} ({name})`.")),
            )
        },
        SingularLookingSetName(name, member, collection) => {
            let collection = collection_keyword(collection);
            warning(
                format!("`{name}` looks singular. Its inferred member type is `{member}`."),
                Some(format!("If you meant `{name}` as the member type, write `a {collection} of {name}es ({name})`.")),
            )
        },
        ImplicitParameterSingular(plural, parameter) => warning(
            format!("`{plural}` does not use the parameter `{parameter}` as its member type."),
            Some(format!("To use `{parameter}`, write `{plural} ({parameter})`.")),
        ),
        PairFieldShadowsElementField(name, owner) => {
            let (set, qualifier) = *owner;
            let owner = match qualifier {
                Some(qualifier) => format!("{qualifier} {set}"),
                None => set,
            };
            warning(
                format!("The pair field `{name}` has the same name as a field on `{owner}`."),
                Some("Give the pair field a different name to distinguish the two fields.".into()),
            )
        },
        ValueTypeNameInUse(name, usage, replacement, site) => {
            let role = match usage {
                ValueTypeNameUse::Set => "a set name",
                ValueTypeNameUse::ClassificationValue => "a classification value",
                ValueTypeNameUse::SubsetQualifier => "a subset qualifier",
            };
            let hint = match replacement.as_deref() {
                None => "Use an existing type or choose a different name for the value type.".into(),
                Some((set, member)) => match (usage, site) {
                    (ValueTypeNameUse::Set, _) | (_, ValueTypeSite::Field) =>
                        format!("Write `{member}` for a member of `{set}`."),
                    (_, ValueTypeSite::ActionInput) =>
                        format!("Take `{member}` and refuse when it is not in `{name} {set}`."),
                    (_, ValueTypeSite::QueryInput) =>
                        format!("Take `{member}`. If membership in `{name} {set}` is required, use optional or many results and return no row for other members."),
                    (_, ValueTypeSite::Output) =>
                        format!("Return `{member}`. To limit the result to `{name} {set}`, check membership before returning it."),
                },
            };
            error(format!("`{name}` is {role}, not a value type."), hint)
        },
    }
}

fn collection_keyword(collection: Collection) -> &'static str {
    match collection {
        Collection::Set => "set",
        Collection::Seq => "seq",
    }
}

fn indentation_hint(unit: usize) -> &'static str {
    if unit == 4 {
        "Indent with four spaces per level."
    } else {
        "Indent with two spaces per level."
    }
}

fn unrecognized(top_level: bool, line: Result<String, Box<Edit>>) -> Message {
    let (hint, text) = match line {
        Ok(text) => (None, text),
        Err(edit) => (Some(*edit), String::new()),
    };
    let message = if top_level {
        "This line is not a declaration, a containment sentence, or a `Rule:` line."
    } else {
        "This line is not a field, a classification, a `unique` line, or a `Rule:` line."
    };
    let hint = match hint {
        Some(edit) => edit_hint(edit),
        None if text == "Rule:" => "Write the rule after `Rule:`.".into(),
        None if rule_marker(&text) => "Prose goes on a line that starts with `Rule:`.".into(),
        None if !top_level && misplaced_modifiers(&text) => {
            "Write `optional` before `unique`, each at most once.".into()
        }
        None if top_level
            && text.contains(" is ")
            && (text.contains(',') || text.contains(" or ")) =>
        {
            "A classification is a field: put it inside a set, under `a set of ... with`.".into()
        }
        None if top_level => {
            "Start with a declaration such as `a set of Items` or put prose after `Rule:`.".into()
        }
        None => "Write a field such as `a Title`, a `unique` line, or a `Rule:` line.".into(),
    };
    error(message, hint)
}

fn edit_hint(edit: Edit) -> String {
    match edit {
        Edit::Keyword { written, keyword } => {
            format!("Did you mean `{keyword}` instead of `{written}`?")
        }
        Edit::Capitalize(word) => format!("Write `{word}` with a capital letter."),
        Edit::Lowercase(word) => format!("Write `{word}` with a lowercase letter."),
        Edit::RemoveWord(word) => format!("Remove `{word}`."),
        Edit::InsertKeyword("or") => "Add `or` before the last value.".into(),
        Edit::InsertKeyword("and") => "Add `and` before the last field.".into(),
        Edit::InsertKeyword(word) => format!("Add `{word}`."),
        Edit::CloseSingular => "Add `)` after the singular.".into(),
        Edit::OpenSingular => "Add `(` before the singular.".into(),
    }
}

fn rule_marker(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or("");
    first != "Rule:" && ["rule:", "invariant:", "note:"].contains(&first.to_lowercase().as_str())
}

fn misplaced_modifiers(text: &str) -> bool {
    let mut words = text.split(' ').filter(|word| !word.is_empty()).peekable();
    if !matches!(words.next(), Some("a" | "an")) {
        return false;
    }
    for modifier in ["optional", "unique"] {
        words.next_if_eq(&modifier);
    }
    matches!(words.next(), Some("optional" | "unique"))
}

type Message = (Severity, String, Option<String>);

fn error(message: impl Into<String>, hint: impl Into<String>) -> Message {
    (Severity::Error, message.into(), Some(hint.into()))
}

fn warning(message: String, hint: Option<String>) -> Message {
    (Severity::Warning, message, hint)
}

fn indentation(levels: usize, extent: &str, direction: &str) -> Message {
    let unit = if levels == 1 { "level" } else { "levels" };
    error(
        format!("This line is indented {levels} {unit} {extent}."),
        format!("Move the indentation {levels} {unit} to the {direction}."),
    )
}
