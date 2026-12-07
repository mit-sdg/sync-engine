use crate::{CheckDiagnostic, Kind, checked::*, messages};

use super::{
    add_once, call_name,
    graph::Graph,
    reads::{Read, Reads},
    report, walk,
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Write<'a> {
    reaction: DeclarationId,
    site: &'a ActionSite,
}

pub(super) fn check(
    declarations: &[Declaration],
    graph: &Graph,
    reads: &Reads<'_>,
    postorder: &[DeclarationId],
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let mut footprints = vec![Vec::new(); declarations.len()];
    for &reaction in postorder {
        let mut writes = Vec::new();
        for site in graph.calls(reaction) {
            add_once(&mut writes, &Write { reaction, site });
            for id in graph.when(&site.action) {
                for found in &footprints[id.0] {
                    add_once(&mut writes, found);
                }
            }
        }
        footprints[reaction.0] = writes;
    }
    let mut check = Order {
        declarations,
        graph,
        reads,
        footprints,
        diagnostics,
    };
    for siblings in graph
        .model
        .actions
        .iter()
        .map(|group| group.when.as_slice())
        .chain([graph.model.started.as_slice()])
    {
        check.siblings(siblings);
    }
    for declaration in declarations {
        let steps = match &declaration.body {
            Body::Request(request) => &request.steps,
            Body::Reaction(reaction) => &reaction.then,
            _ => continue,
        };
        check.steps(steps, Vec::new());
    }
}

struct Order<'a, 'd> {
    declarations: &'a [Declaration],
    graph: &'a Graph,
    reads: &'d Reads<'a>,
    footprints: Vec<Vec<Write<'a>>>,
    diagnostics: &'d mut Vec<CheckDiagnostic>,
}

impl<'a> Order<'a, '_> {
    fn siblings(&mut self, siblings: &[DeclarationId]) {
        if siblings.len() < 2 {
            return;
        }
        for &reader in siblings {
            let Body::Reaction(reaction) = &self.declarations[reader.0].body else {
                continue;
            };
            let mut where_reads = Vec::new();
            for expr in reaction.where_.iter().flat_map(walk::fact) {
                self.reads.collect(expr, &mut where_reads);
            }
            let then_reads = self.body_reads(&reaction.then);
            for &sibling in siblings.iter().filter(|&&id| id != reader) {
                for write in self.footprints[sibling.0].clone() {
                    let instance = write.site.action.instance.as_str();
                    for read in then_reads.iter().filter(|read| read.instance == instance) {
                        self.warn(Kind::SiblingThenRead, sibling, write, read);
                    }
                    if write.reaction == sibling
                        && self
                            .graph
                            .calls(reader)
                            .iter()
                            .any(|site| site.action.instance == instance)
                    {
                        for read in where_reads.iter().filter(|read| read.instance == instance) {
                            self.warn(Kind::SiblingWhereRead, sibling, write, read);
                        }
                    }
                }
            }
        }
    }

    fn body_reads(&self, steps: &'a [Step]) -> Vec<Read<'a>> {
        let mut found = Vec::new();
        let mut blocks = vec![steps];
        while let Some(block) = blocks.pop() {
            for step in block {
                match &step.form {
                    StepForm::If { branches, else_ } => {
                        for branch in branches {
                            for expr in walk::test(&branch.test) {
                                self.reads.collect(expr, &mut found);
                            }
                            blocks.push(&branch.body);
                        }
                        blocks.push(else_);
                    }
                    StepForm::ForEach { each, body } => {
                        for expr in walk::each(each) {
                            self.reads.collect(expr, &mut found);
                        }
                        blocks.push(body);
                    }
                    form => {
                        if let Some(expr) = walk::simple(form) {
                            self.reads.collect(expr, &mut found);
                        }
                    }
                }
                for handler in &step.handlers {
                    if let HandlerAction::Bind(bind) = &handler.action {
                        self.reads.collect(&bind.value, &mut found);
                    }
                }
            }
        }
        found
    }

    fn steps(&mut self, steps: &'a [Step], mut earlier: Vec<Write<'a>>) -> Option<Vec<Write<'a>>> {
        for step in steps {
            match &step.form {
                StepForm::If { branches, else_ } => {
                    let mut joined = None;
                    for branch in branches {
                        for expr in walk::test(&branch.test) {
                            self.earlier_reads(expr, &earlier);
                        }
                        join(&mut joined, self.steps(&branch.body, earlier.clone()));
                    }
                    join(&mut joined, self.steps(else_, earlier));
                    earlier = joined?;
                }
                StepForm::ForEach { each, body } => {
                    for expr in walk::each(each) {
                        self.earlier_reads(expr, &earlier);
                    }
                    if let Some(writes) = self.steps(body, earlier.clone()) {
                        for write in writes {
                            add_once(&mut earlier, &write);
                        }
                    }
                }
                form => {
                    if let Some(expr) = walk::simple(form) {
                        self.earlier_reads(expr, &earlier);
                    }
                    for handler in &step.handlers {
                        if let HandlerAction::Bind(bind) = &handler.action {
                            self.earlier_reads(&bind.value, &earlier);
                        }
                    }
                    if matches!(
                        form,
                        StepForm::Answer(_) | StepForm::Fail(_) | StepForm::CommitError(_)
                    ) {
                        return None;
                    }
                    if let Some(expr) = walk::simple(form) {
                        self.reaction_writes(expr, &mut earlier);
                    }
                    for handler in &step.handlers {
                        if let HandlerAction::Bind(bind) = &handler.action {
                            self.reaction_writes(&bind.value, &mut earlier);
                        }
                    }
                }
            }
        }
        Some(earlier)
    }

    fn reaction_writes(&self, expr: &Expr, earlier: &mut Vec<Write<'a>>) {
        walk::expr(expr, &mut |expr| {
            if let Expression::Call(call) = &expr.form
                && let Target::Action(action) = &call.target
            {
                for reaction in self.graph.when(action) {
                    for write in &self.footprints[reaction.0] {
                        add_once(earlier, write);
                    }
                }
            }
        });
    }

    fn earlier_reads(&mut self, expr: &'a Expr, earlier: &[Write<'a>]) {
        let mut reads = Vec::new();
        self.reads.collect(expr, &mut reads);
        for read in &reads {
            for &write in earlier
                .iter()
                .filter(|write| write.site.action.instance == read.instance)
            {
                self.warn(Kind::EarlierReactionWrite, write.reaction, write, read);
            }
        }
    }

    fn warn(&mut self, kind: Kind, sibling: DeclarationId, write: Write<'_>, read: &Read<'_>) {
        let names = (
            &self.declarations[sibling.0].name,
            &self.declarations[write.reaction.0].name,
        );
        let diagnostic = messages::order_read(
            kind,
            read.site.at,
            names.0,
            names.1,
            &call_name(&write.site.action),
            &read.name,
            read.instance,
        );
        if !self
            .diagnostics
            .iter()
            .any(|entry| entry.file == read.site.file && entry.diagnostic == diagnostic)
        {
            report(self.diagnostics, read.site, diagnostic);
        }
    }
}

fn join<'a>(joined: &mut Option<Vec<Write<'a>>>, writes: Option<Vec<Write<'a>>>) {
    if let Some(writes) = writes {
        let joined = joined.get_or_insert_with(Vec::new);
        for write in writes {
            add_once(joined, &write);
        }
    }
}
