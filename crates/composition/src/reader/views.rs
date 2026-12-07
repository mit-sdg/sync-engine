use super::{Kind, Line, Node, Position, Reader, Rule};
use crate::written::*;

impl<'a> Reader<'a, '_> {
    pub(super) fn view(&mut self, header: &Line<'_>, view: &mut View) {
        if !self.open_body(header, header.position(0)) {
            return;
        }
        let depth = header.depth + 1;
        let Some(first) = self.take(depth) else {
            return;
        };
        let node = self.parse(first, Rule::view_line, Kind::ViewLine);
        if let Some(reads) = node
            .clone()
            .and_then(Node::first)
            .filter(|node| node.rule() == Rule::reads)
        {
            view.body = ViewBody::Reads(reads.reads());
            for parameter in view
                .inputs
                .iter()
                .chain(view.output.iter().flat_map(|row| &row.fields))
            {
                if parameter.kind.is_none() {
                    self.error(Kind::CodeViewType, parameter.name.at);
                }
            }
            self.handlers(false);
            self.no_body(header.depth);
        } else {
            view.body = ViewBody::Facts(self.view_lines(depth, Some((first, node))));
        }
    }

    fn view_lines(
        &mut self,
        depth: usize,
        mut first: Option<(&'a Line<'a>, Option<Node<'a>>)>,
    ) -> Vec<ViewLine> {
        let mut body = Vec::new();
        let mut tail = [false; 3];
        while let Some((line, parsed)) = first.take().or_else(|| {
            let line = self.take(depth)?;
            Some((line, self.parse(line, Rule::view_line, Kind::ViewLine)))
        }) {
            self.handlers(false);
            let Some(node) = parsed else {
                self.skip_body(line.depth);
                continue;
            };
            let mut parts = node.children();
            let Some(node) = parts.next() else { continue };
            let at = node.at();
            let clause = match node.rule() {
                Rule::order_by => Some(0),
                Rule::limit => Some(1),
                Rule::offset => Some(2),
                _ => None,
            };
            if let Some(index) = clause {
                if std::mem::replace(&mut tail[index], true) {
                    self.error(Kind::RepeatedViewClause, at);
                }
            } else if tail.iter().any(|&seen| seen) {
                self.error(Kind::ViewTail, at);
            }
            let nested = node.rule() == Rule::nested;
            if let Some(value) = self.view_line(line, node, parts.next(), at) {
                body.push(Located { at, value });
            }
            if !nested {
                self.no_body(line.depth);
            }
        }
        body
    }

    fn view_line(
        &mut self,
        line: &Line<'_>,
        node: Node<'a>,
        fallback: Option<Node<'a>>,
        at: Position,
    ) -> Option<ViewLineForm> {
        let value = match node.rule() {
            Rule::nested => {
                let (name, output) = self.model(node.nested(), Kind::ViewLine, at)?;
                let body = if self.open_body(line, at) {
                    self.view_lines(line.depth + 1, None)
                } else {
                    Vec::new()
                };
                Some(ViewLineForm::Nested { name, output, body })
            }
            Rule::order_by => node.sort_keys().map(ViewLineForm::OrderBy),
            Rule::limit => node.view_bound().map(ViewLineForm::Limit),
            Rule::offset => node.view_bound().map(ViewLineForm::Offset),
            _ => node
                .fact(fallback)
                .map(|fact| ViewLineForm::Fact(fact.value)),
        };
        self.model(value, Kind::ViewLine, at)
    }
}
