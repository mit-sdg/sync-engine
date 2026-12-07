mod calls;
mod catalog;
mod conditions;
mod effects;
mod env;
mod expressions;
mod facts;
mod finish;
mod headers;
mod reactions;
mod steps;
mod types;
mod views;

use std::collections::HashMap;

use concept::schema::Schema;

use self::{
    catalog::Catalog,
    effects::Event,
    env::Env,
    types::{Match, Types},
};
use crate::{CheckDiagnostic, Kind, Position, Severity, checked as c, messages, written as w};

#[derive(Debug)]
pub struct Checking {
    /// Present when all declarations check successfully.
    pub composition: Option<c::Composition>,
    pub diagnostics: Vec<CheckDiagnostic>,
}

/// Checks the declarations of an app together, in file order.
///
/// Only pass files and schemas that were read without errors.
pub fn check(
    files: &[w::Composition],
    app: &app::App,
    concepts: &HashMap<String, Schema>,
) -> Checking {
    let declarations: Vec<_> = files
        .iter()
        .enumerate()
        .flat_map(|(file, composition)| {
            composition
                .declarations
                .iter()
                .map(move |declaration| (file, declaration))
        })
        .collect();
    let mut checker = Checker::new(app, concepts);
    checker.headers(&declarations);
    let header_diagnostics = std::mem::take(&mut checker.diagnostics);

    // A later body can supply a type used by an earlier body.
    loop {
        checker.pass(&declarations);
        if !checker.types.changed {
            break;
        }
    }
    checker.types.solve_literals();
    let mut checked = loop {
        let checked = checker.pass(&declarations);
        checker.types.solve_literals();
        if !checker.types.changed {
            break checked;
        }
    };
    checker.diagnostics.extend(header_diagnostics);
    for (&site, &ty) in &checker.literal_types {
        if checker.types.ambiguous_classification(ty) {
            checker.diagnostics.push(CheckDiagnostic {
                file: site.file,
                diagnostic: messages::error(Kind::ClassificationValue, site.at),
            });
        }
    }
    for requirement in &checker.ordering {
        if checker.types.unresolved(requirement.ty) {
            checker.diagnostics.push(CheckDiagnostic {
                file: requirement.site.file,
                diagnostic: messages::error(Kind::CannotInfer, requirement.site.at),
            });
        }
    }
    let view_order = checker.check_effects(&mut checked);
    let candidates = effects::condition_warnings(&checked, &checker.effects);
    let mut composition = None;
    let mut trusted = Default::default();
    let mut flow_diagnostics = Vec::new();
    if !has_errors(&checker.diagnostics) {
        let mut program = finish::composition(&checker.types, checked, checker.ordering);
        trusted = crate::flow::analyze(
            &mut program,
            app,
            concepts,
            &effects::flow_effects(&checker.effects),
            &view_order,
            &mut flow_diagnostics,
        );
        if !has_errors(&flow_diagnostics) {
            composition = Some(program);
        }
    }
    checker.diagnostics.extend(
        candidates
            .into_iter()
            .filter_map(|(key, warning)| (!trusted.contains(&key)).then_some(warning)),
    );
    checker.diagnostics.extend(flow_diagnostics);
    checker
        .diagnostics
        .sort_by_key(|d| (d.file, d.diagnostic.at));
    checker.diagnostics.dedup();
    Checking {
        composition,
        diagnostics: checker.diagnostics,
    }
}

fn has_errors(diagnostics: &[CheckDiagnostic]) -> bool {
    diagnostics
        .iter()
        .any(|d| d.diagnostic.severity == Severity::Error)
}

#[derive(Clone)]
enum Header {
    Reaction,
    Request(Vec<c::Field>),
    View(c::Signature),
    Computation(c::Signature),
    Constant(c::Value),
}

struct Checker<'a> {
    catalog: Catalog<'a>,
    types: Types,
    headers: Vec<Header>,
    globals: HashMap<String, c::DeclarationId>,
    literal_types: HashMap<c::Site, c::TypeId>,
    diagnostics: Vec<CheckDiagnostic>,
    ordering: Vec<c::Ordering>,
    events: Vec<Event>,
    effects: Vec<Vec<Event>>,
    answer: Option<c::Value>,
    file: usize,
    next_binding: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Fact,
    Filter,
    Step,
    Read,
    Literal,
}

impl Context {
    fn skips_missing(self) -> bool {
        matches!(self, Self::Fact | Self::Filter)
    }
}

impl<'a> Checker<'a> {
    fn new(app: &'a app::App, concepts: &'a HashMap<String, Schema>) -> Self {
        Self {
            catalog: Catalog::new(app, concepts),
            types: Types::new(),
            headers: Vec::new(),
            globals: HashMap::new(),
            literal_types: HashMap::new(),
            diagnostics: Vec::new(),
            ordering: Vec::new(),
            events: Vec::new(),
            effects: Vec::new(),
            answer: None,
            file: 0,
            next_binding: 0,
        }
    }

    fn pass(&mut self, declarations: &[(usize, &w::Declaration)]) -> Vec<c::Declaration> {
        self.types.begin_pass();
        self.next_binding = 0;
        self.diagnostics.clear();
        self.ordering.clear();
        self.effects.clear();
        declarations
            .iter()
            .enumerate()
            .map(|(index, &(file, declaration))| {
                self.file = file;
                self.answer = None;
                let header = self.headers[index].clone();
                let (name, body) = match (&declaration.value, header) {
                    (w::Form::Request(request), Header::Request(fields)) => (
                        &request.name,
                        c::Body::Request(self.request(request, &fields)),
                    ),
                    (w::Form::View(view), Header::View(signature)) => {
                        (&view.name, c::Body::View(self.view(view, signature)))
                    }
                    (w::Form::Computation(computation), Header::Computation(signature)) => {
                        (&computation.name, c::Body::Computation(signature))
                    }
                    (w::Form::Constant(constant), Header::Constant(expected)) => {
                        let value =
                            self.expression(&constant.value, &Env::default(), Context::Literal);
                        self.compatible(
                            value.value.ty,
                            expected.ty,
                            Match::Same,
                            Kind::TypeMismatch,
                            value.site.at,
                        );
                        self.inferred(value.value.ty, value.site.at);
                        (&constant.name, c::Body::Constant(value))
                    }
                    (w::Form::Reaction(reaction), _) => {
                        (&reaction.name, c::Body::Reaction(self.reaction(reaction)))
                    }
                    _ => unreachable_header(&declaration.value),
                };
                self.effects.push(std::mem::take(&mut self.events));
                c::Declaration {
                    name: name.value.clone(),
                    site: self.site(declaration.at),
                    body,
                }
            })
            .collect()
    }

    fn site(&self, at: Position) -> c::Site {
        c::Site {
            file: self.file,
            at,
        }
    }

    fn error(&mut self, kind: Kind, at: Position) {
        self.diagnostics.push(CheckDiagnostic {
            file: self.file,
            diagnostic: messages::error(kind, at),
        });
    }

    fn inferred(&mut self, ty: c::TypeId, at: Position) {
        if self.types.unresolved(ty) {
            self.error(Kind::CannotInfer, at);
        }
    }

    fn compatible(
        &mut self,
        actual: c::TypeId,
        expected: c::TypeId,
        how: Match,
        kind: Kind,
        at: Position,
    ) -> bool {
        if self.types.match_types(actual, expected, how) {
            return true;
        }
        let kind = if kind == Kind::TypeMismatch
            && (self.types.classification_literal(actual)
                || self.types.classification_literal(expected))
        {
            Kind::ClassificationValue
        } else {
            kind
        };
        self.error(kind, at);
        false
    }

    fn local(&mut self, env: &mut Env, name: &w::Name, value: c::Value) -> c::Local {
        let local = c::Local {
            id: c::BindingId(self.next_binding),
            name: name.value.clone(),
            value,
        };
        self.next_binding += 1;
        if env.find(&name.value).is_some() || self.globals.contains_key(&name.value) {
            self.error(Kind::DuplicateBinding, name.at);
        } else {
            env.locals.push(local.clone());
        }
        local
    }
}

fn unreachable_header(form: &w::Form) -> (&w::Name, c::Body) {
    let name = match form {
        w::Form::Reaction(form) => &form.name,
        w::Form::Request(form) => &form.name,
        w::Form::View(form) => &form.name,
        w::Form::Computation(form) => &form.name,
        w::Form::Constant(form) => &form.name,
    };
    (
        name,
        c::Body::Computation(c::Signature {
            inputs: Vec::new(),
            result: c::ResultShape::Predicate,
        }),
    )
}
