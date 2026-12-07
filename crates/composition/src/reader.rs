mod reactions;
mod steps;
mod views;

use crate::{
    Diagnostic, Kind, Position,
    grammar::{self, Node, Rule},
    layout::{self, Line},
    messages,
    written::*,
};

struct Reader<'a, 'd> {
    lines: &'a [Line<'a>],
    diagnostics: &'d mut Vec<Diagnostic>,
    next: usize,
}

pub(super) fn read(lines: &[Line<'_>], diagnostics: &mut Vec<Diagnostic>) -> Composition {
    let mut reader = Reader {
        lines,
        diagnostics,
        next: 0,
    };
    let mut declarations = Vec::new();
    while let Some(line) = reader.take(0) {
        let at = line.position(0);
        let Some(mut value) = reader.read_line(
            line,
            Rule::declaration,
            Kind::Declaration,
            Node::declaration,
        ) else {
            reader.skip_body(line.depth);
            continue;
        };

        reader.handlers(false);
        match &mut value {
            Form::Reaction(reaction) => reader.reaction(line, reaction),
            Form::Request(request) => request.steps = reader.steps(line, at),
            Form::View(view) => reader.view(line, view),
            Form::Computation(_) | Form::Constant(_) => reader.no_body(line.depth),
        }
        declarations.push(Located { at, value });
    }
    Composition { declarations }
}

impl<'a> Reader<'a, '_> {
    fn peek(&self) -> Option<&'a Line<'a>> {
        self.lines.get(self.next)
    }

    fn take(&mut self, depth: usize) -> Option<&'a Line<'a>> {
        self.handlers(false);
        let line = self.peek().filter(|line| line.depth >= depth)?;
        self.next += 1;
        if let Some(problem) = layout::depth_problem(line, depth) {
            self.diagnostics.push(problem);
        }
        Some(line)
    }

    fn open_body(&mut self, line: &Line<'_>, at: Position) -> bool {
        if !self.has_body(line.depth) {
            self.error(Kind::MissingBody, at);
            return false;
        }
        if line.depth >= layout::MAX_NESTING {
            self.error(Kind::Nesting, at);
            self.skip_body(line.depth);
            return false;
        }
        true
    }

    fn has_body(&self, depth: usize) -> bool {
        self.peek().is_some_and(|next| next.depth > depth)
    }

    fn no_body(&mut self, depth: usize) {
        if let Some(next) = self.peek().filter(|next| next.depth > depth) {
            self.error(Kind::UnexpectedBody, next.position(0));
            self.skip_body(depth);
        }
    }

    fn skip_body(&mut self, depth: usize) {
        while self
            .peek()
            .is_some_and(|next| next.handler || next.depth > depth)
        {
            self.next += 1;
        }
    }

    fn handlers(&mut self, allowed: bool) -> Vec<Handler> {
        let mut handlers = Vec::new();
        while let Some(line) = self.peek().filter(|next| next.handler) {
            self.next += 1;
            if !allowed {
                self.error(Kind::HandlerWithoutStep, line.position(0));
            } else if let Some(handler) =
                self.read_line(line, Rule::handler_line, Kind::Handler, Node::handler)
            {
                handlers.push(handler);
            }
        }
        handlers
    }

    fn parse(&mut self, line: &'a Line<'a>, rule: Rule, kind: Kind) -> Option<Node<'a>> {
        if line.too_deep {
            return None;
        }
        match grammar::parse(line, rule) {
            Ok(node) => Some(node),
            Err(at) => {
                self.error(kind, at);
                None
            }
        }
    }

    fn read_line<T>(
        &mut self,
        line: &'a Line<'a>,
        rule: Rule,
        kind: Kind,
        read: impl FnOnce(Node<'a>) -> Option<T>,
    ) -> Option<T> {
        let node = self.parse(line, rule, kind)?.first()?;
        let at = node.at();
        self.model(read(node), kind, at)
    }

    fn model<T>(&mut self, value: Option<T>, kind: Kind, at: Position) -> Option<T> {
        if value.is_none() {
            self.error(kind, at);
        }
        value
    }

    fn error(&mut self, kind: Kind, at: Position) {
        self.diagnostics.push(messages::error(kind, at));
    }
}
