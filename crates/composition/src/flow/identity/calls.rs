use crate::checked as c;

use super::super::{
    add_once,
    graph::{Graph, Write},
    walk,
};
use super::Check;
use super::proof;
use super::value::{Part, Scope, Token, Value, leaves};

impl<'a> Check<'a, '_> {
    pub(super) fn call(
        &mut self,
        expr: &'a c::Expr,
        call: &'a c::Invocation,
        scope: &mut Scope<'a>,
    ) -> Value<'a> {
        let parts = self.values(
            call.arguments
                .iter()
                .map(|arg| (arg.part.as_str(), &arg.value)),
            scope,
        );
        if let Some(trusted) = &mut self.trusted {
            for check in &call.membership_checks {
                if parts
                    .iter()
                    .any(|(part, value)| *part == check.part && value.member(&check.identity))
                {
                    trusted.insert((expr.site, check.part.clone()));
                }
            }
        }
        if proof::total_row(call) {
            self.proofs
                .view(call, |arg, _| argument(&parts, &arg.part), scope);
            for check in &call.membership_checks {
                if let Some(arg) = call.arguments.iter().find(|arg| arg.part == check.part) {
                    proof::record_member(scope, &arg.value, &check.identity);
                }
            }
        }
        let mut result = self
            .view_result(expr, call, &parts)
            .unwrap_or_else(|| self.result(expr.site, expr.value.ty, None, &parts));
        match &call.target {
            c::Target::Query(query) => {
                result.members = leaves(&self.program.types, expr.value.ty)
                    .into_iter()
                    .filter(|(kind, _)| kind.instance == query.instance)
                    .collect();
            }
            c::Target::Action(action) => self.action(expr.site, action, call, &parts, scope),
            _ => {}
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
        if let Some(trace) = &mut self.reaches
            && parts.iter().any(|(_, value)| !value.traces.is_empty())
        {
            let followed = trace.following.len();
            for (part, value) in parts {
                for item in &value.traces {
                    if item.origin.kind.instance != action.instance
                        && !value
                            .members
                            .contains(&(item.origin.kind, item.path.clone()))
                        && !scope.tested(item)
                        && !scope.excluded(item)
                    {
                        trace.unchecked(&item.origin, action, site, part);
                    }
                }
            }
            let following = trace.following.clone();
            let trusted = self.trusted.take();
            for &id in self.graph.after(action) {
                if let Some((_, mut selected)) =
                    self.triggered(id, site, action, call, parts, scope)
                {
                    selected.clear_members();
                    if let Some(trace) = &mut self.reaches {
                        trace.after.push_back((id, selected, following.clone()));
                    }
                }
            }
            for &id in self.graph.when(action) {
                if let Some((reaction, selected)) =
                    self.triggered(id, site, action, call, parts, scope)
                {
                    self.reaction(id, reaction, selected, Some(action));
                }
            }
            self.trusted = trusted;
            if let Some(trace) = &mut self.reaches {
                trace.following.truncate(followed);
            }
        }
        for instance in written(self.graph, self.footprints, action) {
            scope.write(instance);
        }
    }

    fn triggered(
        &self,
        id: c::DeclarationId,
        site: c::Site,
        action: &c::ConceptCall,
        call: &'a c::Invocation,
        parts: &[(&str, Value<'a>)],
        scope: &Scope<'a>,
    ) -> Option<(&'a c::Reaction, Scope<'a>)> {
        let c::Body::Reaction(reaction) = &self.program.declarations[id.0].body else {
            return None;
        };
        let (c::Trigger::When(triggers) | c::Trigger::After(triggers)) = &reaction.trigger else {
            return None;
        };
        let trigger = triggers.iter().find(|trigger| &trigger.action == action)?;
        let mut selected = scope.with_tests();
        for part in &trigger.inputs {
            let mut value = argument(parts, &part.part);
            value.forget_members(&[&action.instance]);
            selected.set(part.local, value);
        }
        if let c::ResultShape::Row { fields, .. } = &call.signature.result {
            for part in &trigger.outputs {
                if let Some(field) = fields.iter().find(|field| field.name == part.part) {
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
        Some((reaction, selected))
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
) -> Vec<&'s str> {
    let mut found = Vec::new();
    walk::expr(expr, &mut |expr| {
        if let c::Expression::Call(call) = &expr.form
            && let c::Target::Action(action) = &call.target
        {
            for instance in written(graph, footprints, action) {
                add_once(&mut found, &instance);
            }
        }
    });
    found
}

pub(super) fn argument<'a>(parts: &[(&str, Value<'a>)], part: &str) -> Value<'a> {
    parts
        .iter()
        .find(|(name, _)| *name == part)
        .map_or_else(Value::default, |(_, value)| value.clone())
}
