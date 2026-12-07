use composition::{
    Position,
    written::{
        Answer, ArgumentForm, CallTarget, Collection, Comparison, Expression, FactForm, Form,
        HandlerAction, Literal, Otherwise, Pattern, Presence, RowCount, StepAction, Test, Trigger,
        TypeName, ViewBody, ViewLineForm,
    },
};

fn clean(text: &str) -> Vec<composition::written::Declaration> {
    let reading = composition::read(text);
    assert!(reading.diagnostics.is_empty(), "{:?}", reading.diagnostics);
    reading.composition.declarations
}

#[test]
fn request_inputs_bindings_and_handlers_keep_their_spelling_and_positions() {
    let declarations = clean(concat!(
        "\u{feff}request make(optional user: Accounting.User as target, size: Count = 20)\n",
        "\tat \"make -- \\\"record\\\"\" -- transport address\n",
        "  on = App.read(user: target,\n",
        "état: \"-- [(\") -- ] this is a comment\n",
        "otherwise Missing\n",
        "      on Denied: fail Forbidden\n",
        "\ton Broken: commit error Unavailable\n",
        "on Existing: on = App.other(target)\n",
        "  (item, answer) = App.make(size) otherwise none\n",
        "  answer = on\n",
        "  answer (item, answer: none, on.état)\n",
    ));
    let Form::Request(request) = &declarations[0].value else {
        panic!()
    };
    assert_eq!(declarations[0].at, Position { line: 1, column: 1 });
    assert_eq!(request.inputs[0].parameter.presence, Presence::Optional);
    assert_eq!(request.inputs[0].parameter.name.value, "user");
    assert_eq!(request.inputs[0].local.as_ref().unwrap().value, "target");
    assert!(matches!(
        request.inputs[0]
            .parameter
            .kind
            .as_ref()
            .unwrap()
            .value
            .name,
        TypeName::Qualified(_)
    ));
    assert_eq!(
        request.inputs[1].default.as_ref().unwrap().value,
        Expression::Literal(Literal::Number("20".into()))
    );
    let address = request.address.as_ref().unwrap();
    assert_eq!(address.value, "make -- \\\"record\\\"");
    assert_eq!(address.at, Position { line: 2, column: 5 });

    let first = &request.steps[0];
    let StepAction::Name(binding) = &first.value.action else {
        panic!()
    };
    assert!(matches!(&binding.pattern, Pattern::Name(name) if name.value == "on"));
    assert_eq!(
        binding.otherwise.as_ref().unwrap().at,
        Position { line: 5, column: 1 }
    );
    assert!(
        matches!(&binding.otherwise.as_ref().unwrap().value, Otherwise::Error(name) if name.value == "Missing")
    );
    let Expression::Call(call) = &binding.value.value else {
        panic!()
    };
    assert_eq!(call.arguments[1].at, Position { line: 4, column: 1 });
    let ArgumentForm::Labelled { name, value } = &call.arguments[1].value else {
        panic!()
    };
    assert_eq!(name.value, "état");
    assert_eq!(value.at, Position { line: 4, column: 7 });
    assert_eq!(
        value.value,
        Expression::Literal(Literal::Text("-- [(".into()))
    );
    assert_eq!(first.value.handlers.len(), 3);
    let denial = &first.value.handlers[0].value;
    assert_eq!(
        denial.code.at,
        Position {
            line: 6,
            column: 10
        }
    );
    assert!(matches!(denial.action.value, HandlerAction::Fail(_)));
    assert!(matches!(
        first.value.handlers[1].value.action.value,
        HandlerAction::CommitError(_)
    ));
    assert!(matches!(
        first.value.handlers[2].value.action.value,
        HandlerAction::Name(_)
    ));

    let StepAction::Name(binding) = &request.steps[1].value.action else {
        panic!()
    };
    assert!(matches!(&binding.pattern, Pattern::Row(row) if row.value[1].value == "answer"));
    assert_eq!(binding.otherwise.as_ref().unwrap().value, Otherwise::None);
    assert!(matches!(request.steps[2].value.action, StepAction::Name(_)));
    let StepAction::Answer(Answer::Fields(fields)) = &request.steps[3].value.action else {
        panic!()
    };
    assert!(
        matches!(&fields[0].value, ArgumentForm::Shorthand { name, fields } if name.value == "item" && fields.is_empty())
    );
    assert!(
        matches!(&fields[1].value, ArgumentForm::Labelled { value, .. } if value.value == Expression::Literal(Literal::None))
    );
    assert!(
        matches!(&fields[2].value, ArgumentForm::Shorthand { name, fields }
        if name.value == "on" && fields[0].value == "état")
    );
}

#[test]
fn reaction_sections_and_branches_keep_their_structure() {
    let declarations = clean(
        "reaction Sync\n  after\n    A.update(part: item) : (state)\nor B.update(item) : (state)\n  where each x in state\n  then\n    if row = A.row(x) where exists row.value\n      A.touch(x)\n     on AlreadyUpdated: ignore\n    else if x is an A.Item\n      A.other(x)\n    else\n      for each part in x where part is not x\n        B.touch(part)\n\nreaction Boot\n  when started\n  then A.ensure()\n     on AlreadyExists: ignore\n",
    );
    let Form::Reaction(reaction) = &declarations[0].value else {
        panic!()
    };
    let Trigger::After(actions) = &reaction.trigger.as_ref().unwrap().value else {
        panic!()
    };
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].inputs[0].local.as_ref().unwrap().value, "item");
    assert_eq!(
        actions[1].outputs.as_ref().unwrap().value[0].part.value,
        "state"
    );
    assert!(matches!(reaction.where_[0].value, FactForm::Each(_)));
    let StepAction::If { branches, else_ } = &reaction.then[0].value.action else {
        panic!()
    };
    assert!(matches!(
        &branches[0].test,
        Test::Lookup {
            filter: Some(_),
            ..
        }
    ));
    assert!(
        matches!(&branches[1].test, Test::Condition(test) if matches!(test.value, Expression::IsKind { .. }))
    );
    assert_eq!(branches[0].body[0].value.handlers.len(), 1);
    let StepAction::ForEach { each, body } = &else_.as_ref().unwrap().value[0].value.action else {
        panic!()
    };
    assert!(each.filter.is_some());
    assert_eq!(body.len(), 1);
    let Form::Reaction(boot) = &declarations[1].value else {
        panic!()
    };
    assert_eq!(boot.trigger.as_ref().unwrap().value, Trigger::Started);
    assert_eq!(
        boot.then[0].value.handlers[0].value.action.value,
        HandlerAction::Ignore
    );
}

#[test]
fn view_headers_and_final_clauses_keep_their_places() {
    let declarations = clean(
        "view sample(optional : Count, source) : optional (optional amount, details)\n  optional is source\n  limit is source\n  or = source\n  and : many (item)\n    each item in source\n  details : many (item)\n    each item in source\n    offset 1\n  include amount from Ledger.rows(source) otherwise none\n  order by amount descending, source\n  limit 3\n  offset optional\n\nview coded(list: seq of Ledger.Item)\n : many (optional item: Ledger.Item)\n  reads Ledger, Rostering\n\ncomputation prepare(list: set of Ledger.Item) : (result: Ledger.Summary)\n",
    );
    let Form::View(view) = &declarations[0].value else {
        panic!()
    };
    assert_eq!(view.inputs[0].presence, Presence::Required);
    assert_eq!(view.output.as_ref().unwrap().count, RowCount::Optional);
    assert_eq!(
        view.output.as_ref().unwrap().fields[0].presence,
        Presence::Optional
    );
    let ViewBody::Facts(facts) = &view.body else {
        panic!()
    };
    assert!(matches!(
        facts[1].value,
        ViewLineForm::Fact(FactForm::Condition(_))
    ));
    assert!(matches!(
        facts[2].value,
        ViewLineForm::Fact(FactForm::Name(_))
    ));
    assert!(matches!(&facts[3].value, ViewLineForm::Nested { name, .. } if name.value == "and"));
    let ViewLineForm::Nested { body, .. } = &facts[4].value else {
        panic!()
    };
    assert!(matches!(body[1].value, ViewLineForm::Offset(_)));
    assert!(
        matches!(&facts[5].value, ViewLineForm::Fact(FactForm::Include { otherwise: Some(otherwise), .. }) if otherwise.value == Otherwise::None)
    );
    let ViewLineForm::OrderBy(keys) = &facts[6].value else {
        panic!()
    };
    assert!(keys[0].descending.is_some());
    assert!(keys[1].descending.is_none());
    let Form::View(coded) = &declarations[1].value else {
        panic!()
    };
    assert_eq!(
        coded.inputs[0].kind.as_ref().unwrap().value.collection,
        Some(Collection::Seq)
    );
    assert!(matches!(&coded.body, ViewBody::Reads(names) if names.value[1].value == "Rostering"));
    let Form::Computation(computation) = &declarations[2].value else {
        panic!()
    };
    assert_eq!(
        computation.inputs[0]
            .kind
            .as_ref()
            .unwrap()
            .value
            .collection,
        Some(Collection::Set)
    );
}

#[test]
fn boolean_precedence_and_argument_forms_are_written_not_resolved() {
    let declarations = clean(
        "request choose(list)\n  check not a is b\nand x <= 3 or y in A.Items otherwise Bad\n  value = count(each x in list where x > 0 select x)\n  App.apply(row.item, discard: [Draft, false], at: now)\n  value = first(list)\n  answer get(2)\n",
    );
    let Form::Request(request) = &declarations[0].value else {
        panic!()
    };
    let StepAction::Check { condition, .. } = &request.steps[0].value.action else {
        panic!()
    };
    let Expression::Or(junction) = &condition.value else {
        panic!()
    };
    let Expression::And(and) = &junction.first.value else {
        panic!()
    };
    let Expression::Not { operand, .. } = &and.first.value else {
        panic!()
    };
    assert!(matches!(&operand.value, Expression::Compare { op, .. } if op.value == Comparison::Is));
    assert_eq!(and.rest[0].0, Position { line: 3, column: 1 });
    assert!(
        matches!(&and.rest[0].1.value, Expression::Compare { op, .. } if op.value == Comparison::LessOrEqual)
    );
    assert!(
        matches!(&junction.rest[0].1.value, Expression::Compare { op, right, .. }
        if op.value == Comparison::In && matches!(right.value, Expression::ConceptMember(_)))
    );
    let StepAction::Name(binding) = &request.steps[1].value.action else {
        panic!()
    };
    let Expression::Call(call) = &binding.value.value else {
        panic!()
    };
    assert!(matches!(&call.target, CallTarget::Local(name) if name.value == "count"));
    let ArgumentForm::Unlabelled(argument) = &call.arguments[0].value else {
        panic!()
    };
    assert!(
        matches!(&argument.value, Expression::Comprehension(list) if list.each.filter.is_some() && list.select.is_some())
    );
    let StepAction::Call(call) = &request.steps[2].value.action else {
        panic!()
    };
    assert!(
        matches!(&call.arguments[0].value, ArgumentForm::Shorthand { name, fields } if name.value == "row" && fields[0].value == "item")
    );
    assert!(
        matches!(&call.arguments[2].value, ArgumentForm::Labelled { value, .. } if value.value == Expression::Now)
    );
    let StepAction::Answer(Answer::Call(call)) = &request.steps[4].value.action else {
        panic!()
    };
    assert!(matches!(
        call.arguments[0].value,
        ArgumentForm::Unlabelled(_)
    ));
}
