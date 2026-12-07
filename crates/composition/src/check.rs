mod calls;
mod catalog;
mod conditions;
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
    let headers = checker.headers(&declarations);
    checker.headers = &headers;
    let header_diagnostics = std::mem::take(&mut checker.diagnostics);

    // A later body can supply a type used by an earlier body.
    loop {
        checker.pass();
        if !checker.types.changed {
            break;
        }
    }
    checker.types.solve_literals();
    let checked = loop {
        let checked = checker.pass();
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
        if checker.types.unresolved(requirement.ty)
            && !checker.depends_on_unresolved_call(requirement.ty)
        {
            checker.diagnostics.push(CheckDiagnostic {
                file: requirement.site.file,
                diagnostic: messages::error(Kind::CannotInfer, requirement.site.at),
            });
        }
    }
    let view_order = crate::flow::view_order(&checked, &mut checker.diagnostics);
    let mut composition = None;
    if has_errors(&checker.diagnostics) {
        crate::flow::condition_warnings(
            &checked,
            &view_order,
            &checker.body_errors,
            &mut checker.diagnostics,
        );
    } else {
        let mut program = finish::composition(&checker.types, checked, checker.ordering);
        crate::flow::analyze(
            &mut program,
            app,
            concepts,
            &checker.body_errors,
            &view_order,
            &mut checker.diagnostics,
        );
        if !has_errors(&checker.diagnostics) {
            composition = Some(program);
        }
    }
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

struct Declaration<'w> {
    site: c::Site,
    form: Header<'w>,
}

enum Header<'w> {
    Reaction(&'w w::Reaction),
    Request(&'w w::Request, Vec<c::Field>),
    View(&'w w::View, c::Signature),
    Computation(&'w w::Computation, c::Signature),
    Constant(&'w w::Constant, c::Value),
}

struct Checker<'a> {
    catalog: Catalog<'a>,
    types: Types,
    headers: &'a [Declaration<'a>],
    globals: HashMap<String, c::DeclarationId>,
    literal_types: HashMap<c::Site, c::TypeId>,
    diagnostics: Vec<CheckDiagnostic>,
    ordering: Vec<c::Ordering>,
    written_errors: Vec<c::ErrorSource>,
    unresolved_calls: usize,
    unresolved_arguments: Vec<c::TypeId>,
    body_errors: Vec<Vec<c::ErrorSource>>,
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
            headers: &[],
            globals: HashMap::new(),
            literal_types: HashMap::new(),
            diagnostics: Vec::new(),
            ordering: Vec::new(),
            written_errors: Vec::new(),
            unresolved_calls: 0,
            unresolved_arguments: Vec::new(),
            body_errors: Vec::new(),
            answer: None,
            file: 0,
            next_binding: 0,
        }
    }

    fn pass(&mut self) -> Vec<c::Declaration> {
        self.types.begin_pass();
        self.next_binding = 0;
        self.diagnostics.clear();
        self.ordering.clear();
        self.body_errors.clear();
        self.unresolved_arguments.clear();
        self.headers
            .iter()
            .map(|declaration| {
                self.file = declaration.site.file;
                self.answer = None;
                self.unresolved_calls = 0;
                let (name, body) = match &declaration.form {
                    Header::Request(request, fields) => (
                        &request.name,
                        c::Body::Request(self.request(request, fields)),
                    ),
                    Header::View(view, signature) => (
                        &view.name,
                        c::Body::View(self.view(view, signature.clone())),
                    ),
                    Header::Computation(computation, signature) => {
                        (&computation.name, c::Body::Computation(signature.clone()))
                    }
                    Header::Constant(constant, expected) => {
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
                    Header::Reaction(reaction) => {
                        (&reaction.name, c::Body::Reaction(self.reaction(reaction)))
                    }
                };
                self.body_errors
                    .push(std::mem::take(&mut self.written_errors));
                c::Declaration {
                    name: name.value.clone(),
                    site: declaration.site,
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
        if self.types.unresolved(ty) && !self.depends_on_unresolved_call(ty) {
            self.error(Kind::CannotInfer, at);
        }
    }

    fn depends_on_unresolved_call(&self, ty: c::TypeId) -> bool {
        match self.types.get(ty) {
            Some(c::Type::List { element, .. }) => self.depends_on_unresolved_call(element.ty),
            Some(c::Type::Row { fields, .. }) => fields
                .iter()
                .any(|field| self.depends_on_unresolved_call(field.value.ty)),
            _ => self
                .unresolved_arguments
                .iter()
                .any(|&arg| self.types.root(arg) == self.types.root(ty)),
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
