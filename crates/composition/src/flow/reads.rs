use crate::checked::*;

use super::{add_once, call_name, walk};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Read<'a> {
    pub instance: &'a str,
    pub name: String,
    pub site: Site,
}

#[derive(Clone, Copy)]
enum Source<'a> {
    Query(&'a ConceptCall),
    Member(&'a Identity),
    Code(DeclarationId),
    View(DeclarationId),
}

pub(super) struct Reads<'a> {
    declarations: &'a [Declaration],
    sources: Vec<Vec<Source<'a>>>,
}

impl<'a> Reads<'a> {
    pub fn new(declarations: &'a [Declaration]) -> Self {
        let sources = declarations
            .iter()
            .enumerate()
            .map(|(id, declaration)| {
                let mut sources = Vec::new();
                if let Body::View(view) = &declaration.body {
                    match &view.body {
                        ViewBody::Code { .. } => sources.push(Source::Code(DeclarationId(id))),
                        ViewBody::Facts(rows) => {
                            walk::view(rows, &mut |value| sources.extend(source(value)))
                        }
                    }
                }
                sources
            })
            .collect();
        Self {
            declarations,
            sources,
        }
    }

    pub fn collect(&self, value: &'a Expr, found: &mut Vec<Read<'a>>) {
        walk::expr(value, &mut |value| {
            if let Some(source) = source(value) {
                let mut read = |instance, name| {
                    add_once(
                        found,
                        &Read {
                            instance,
                            name,
                            site: value.site,
                        },
                    )
                };
                self.visit(source, |source| match source {
                    Source::Query(query) => read(&query.instance, call_name(query)),
                    Source::Member(identity) => read(
                        &identity.instance,
                        format!("membership in {}.{}", identity.instance, identity.set),
                    ),
                    Source::Code(id) => {
                        let declaration = &self.declarations[id.0];
                        if let Body::View(View {
                            body: ViewBody::Code { reads },
                            ..
                        }) = &declaration.body
                        {
                            for instance in reads {
                                read(
                                    instance,
                                    format!("{} (view written in code)", declaration.name),
                                );
                            }
                        }
                    }
                    Source::View(_) => {}
                });
            }
        });
    }

    pub fn code_views(&self, id: DeclarationId) -> Vec<DeclarationId> {
        let mut found = Vec::new();
        self.visit(Source::View(id), |source| {
            if let Source::Code(id) = source {
                add_once(&mut found, &id);
            }
        });
        found
    }

    fn visit(&self, source: Source<'a>, mut visit: impl FnMut(Source<'a>)) {
        let mut seen = Vec::new();
        let mut pending = vec![source];
        while let Some(source) = pending.pop() {
            if let Source::View(id) = source {
                if !seen.contains(&id) {
                    seen.push(id);
                    pending.extend(self.sources[id.0].iter().rev().copied());
                }
            } else {
                visit(source);
            }
        }
    }
}

fn source(value: &Expr) -> Option<Source<'_>> {
    match &value.form {
        Expression::Member(_, identity) => Some(Source::Member(identity)),
        Expression::Call(call) => match &call.target {
            Target::View(id) => Some(Source::View(*id)),
            Target::Query(query) => Some(Source::Query(query)),
            _ => None,
        },
        _ => None,
    }
}
