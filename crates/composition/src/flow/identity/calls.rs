use crate::checked as c;

use super::super::{
    add_once,
    graph::{Graph, Write},
    walk,
};
use super::Check;
use super::proof;
use super::reaches::TriggeredBy;
use super::value::{Part, Scope, Token, Value, leaves};

impl<'a> Check<'a, '_> {
    pub(super) fn call(
        &mut self,
        expr: &'a c::Expr,
        call: &'a c::Invocation,
        scope: &mut Scope<'a>,
    ) -> Value<'a> {
        let mut parts: Vec<(&str, Value<'a>)> = Vec::new();
        for arg in &call.arguments {
            let value = self.expr(&arg.value, scope);
            if !parts.is_empty() {
                let mut written = Vec::new();
                expression_writes(self.graph, self.footprints, &arg.value, &mut written);
                for (_, earlier) in &mut parts {
                    for instance in &written {
                        earlier.write(instance);
                    }
                }
            }
            parts.push((&arg.part, value));
        }
        for check in &call.membership_checks {
            if parts
                .iter()
                .any(|(part, value)| *part == check.part && value.member(&check.identity))
            {
                add_once(
                    self.trusted.entry(expr.site).or_default(),
                    &(check.part.clone(), check.identity.clone()),
                );
            }
        }
        if proof::total_row(call) {
            self.proofs
                .view(call, |arg, _| argument(&parts, &arg.part), scope);
            for check in &call.membership_checks {
                scope.record_test(&argument(&parts, &check.part).traces, &check.identity);
            }
        }
        let mut result = self.result(expr.site, expr.value.ty, None, &parts);
        if let c::Target::Query(query) = &call.target {
            result.members = leaves(&self.program.types, expr.value.ty)
                .into_iter()
                .filter(|(kind, _)| kind.instance == query.instance)
                .collect();
        }
        if let c::Target::Action(action) = &call.target {
            self.action(expr.site, action, call, &parts, scope);
        }
        result
    }

    fn action(
        &mut self,
        site: c::Site,
        action: &'a c::ConceptCall,
        call: &'a c::Invocation,
        parts: &[(&'a str, Value<'a>)],
        scope: &mut Scope<'a>,
    ) {
        if let Some(calls) = &mut self.calls
            && parts.iter().any(|(_, value)| !value.traces.is_empty())
        {
            let mut unchecked = Vec::new();
            for (part, value) in parts {
                for trace in value.traces.iter().filter(|trace| {
                    trace.origin.kind.instance != action.instance
                        && !value
                            .members
                            .contains(&(trace.origin.kind, trace.path.clone()))
                        && !scope.tested(trace)
                        && !scope.excluded(trace)
                }) {
                    add_once(&mut unchecked, &(trace.origin.clone(), *part));
                }
            }
            let call_id = calls.record(self.parent, action, site, unchecked);
            let when = self
                .graph
                .when(action)
                .iter()
                .map(|id| (id, TriggeredBy::When(call_id)));
            let after = self
                .graph
                .after(action)
                .iter()
                .map(|id| (id, TriggeredBy::After(call_id)));
            for (&id, parent) in when.chain(after) {
                if let c::Body::Reaction(reaction) = &self.program.declarations[id.0].body {
                    let (c::Trigger::When(triggers) | c::Trigger::After(triggers)) =
                        &reaction.trigger
                    else {
                        continue;
                    };
                    let mut cases = Vec::new();
                    for trigger in triggers.iter().filter(|trigger| &trigger.action == action) {
                        let mut selected = scope.with_tests();
                        for part in &trigger.inputs {
                            let mut value = argument(parts, &part.part);
                            value.write(&action.instance);
                            selected.set(part.local, value);
                        }
                        if let c::ResultShape::Row { fields, .. } = &call.signature.result {
                            for part in &trigger.outputs {
                                if let Some(field) =
                                    fields.iter().find(|field| field.name == part.part)
                                {
                                    selected.set(
                                        part.local,
                                        self.result(
                                            site,
                                            field.value.ty,
                                            (fields.len() > 1).then_some(field.name.as_str()),
                                            parts,
                                        ),
                                    );
                                }
                            }
                        }
                        if matches!(parent, TriggeredBy::After(_)) {
                            selected.clear_members();
                        }
                        add_once(&mut cases, &selected);
                    }
                    self.pending
                        .extend(cases.into_iter().map(|scope| (id, scope, parent)));
                }
            }
        }
        for instance in written(self.graph, self.footprints, action) {
            scope.write(instance);
        }
    }

    pub(super) fn before_siblings(
        &self,
        siblings: &[c::DeclarationId],
        id: c::DeclarationId,
        scope: &mut Scope<'a>,
    ) {
        for sibling in siblings.iter().take_while(|&&sibling| sibling != id) {
            for write in &self.footprints[sibling.0] {
                scope.write(&write.site.action.instance);
            }
        }
    }

    fn result(
        &self,
        site: c::Site,
        ty: c::TypeId,
        field: Option<&'a str>,
        parts: &[(&str, Value<'a>)],
    ) -> Value<'a> {
        let mut result = Value::default();
        for (kind, path) in leaves(&self.program.types, ty) {
            for trace in parts
                .iter()
                .flat_map(|(_, value)| &value.traces)
                .filter(|trace| trace.origin.kind == kind)
            {
                let mut trace = trace.clone();
                trace.path = path.clone();
                let slot = field
                    .into_iter()
                    .map(Part::Field)
                    .chain(path.iter().cloned())
                    .collect();
                trace.token = Token::Call(site, slot);
                add_once(&mut result.traces, &trace);
            }
        }
        result
    }
}

fn written<'s>(
    graph: &'s Graph,
    footprints: &'s [Vec<Write<'s>>],
    action: &'s c::ConceptCall,
) -> impl Iterator<Item = &'s str> {
    std::iter::once(action.instance.as_str()).chain(graph.when(action).iter().flat_map(|id| {
        footprints[id.0]
            .iter()
            .map(|write| write.site.action.instance.as_str())
    }))
}

pub(super) fn expression_writes<'s>(
    graph: &'s Graph,
    footprints: &'s [Vec<Write<'s>>],
    expr: &'s c::Expr,
    found: &mut Vec<&'s str>,
) {
    walk::expr(expr, &mut |expr| {
        if let c::Expression::Call(call) = &expr.form
            && let c::Target::Action(action) = &call.target
        {
            for instance in written(graph, footprints, action) {
                add_once(found, &instance);
            }
        }
    });
}

fn argument<'a>(parts: &[(&str, Value<'a>)], part: &str) -> Value<'a> {
    parts
        .iter()
        .find(|(name, _)| *name == part)
        .map_or_else(Value::default, |(_, value)| value.clone())
}
