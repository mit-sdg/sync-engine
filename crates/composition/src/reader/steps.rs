use super::{Kind, Line, Node, Position, Reader, Rule};
use crate::grammar;
use crate::written::*;

impl<'a> Reader<'a, '_> {
    pub(super) fn steps(&mut self, opener: &Line<'_>, at: Position) -> Vec<Step> {
        let mut steps = Vec::new();
        if self.open_body(opener, at) {
            while let Some(line) = self.take(opener.depth + 1) {
                let Some(node) = self
                    .parse(line, Rule::step_line, Kind::Step)
                    .and_then(Node::first)
                else {
                    self.skip_body(line.depth);
                    continue;
                };
                if matches!(node.rule(), Rule::else_if | Rule::else_block) {
                    self.error(Kind::ElseWithoutIf, node.at());
                    self.skip_body(line.depth);
                } else if let Some(step) = self.step(line, node) {
                    steps.push(step);
                }
            }
        }
        steps
    }

    pub(super) fn step(&mut self, line: &'a Line<'a>, node: Node<'a>) -> Option<Step> {
        let at = node.at();
        let handlers = self.handlers(true);
        let mut action = self.model(node.clone().step(), Kind::Step, at)?;
        match &mut action {
            StepAction::If { branches, else_ } => {
                if let Some(branch) = self.branch(line, node) {
                    branches.push(branch);
                }
                while let Some((line, node)) = self.next_branch(line.depth) {
                    self.handlers(false);
                    if node.rule() == Rule::else_block {
                        let at = node.at();
                        *else_ = Some(Located {
                            at,
                            value: self.steps(line, at),
                        });
                        break;
                    }
                    if let Some(branch) = self.branch(line, node) {
                        branches.push(branch);
                    }
                }
            }
            StepAction::ForEach { body, .. } => *body = self.steps(line, at),
            _ => self.no_body(line.depth),
        }
        Some(Located {
            at,
            value: StepForm { action, handlers },
        })
    }

    fn branch(&mut self, line: &Line<'_>, node: Node<'a>) -> Option<Branch> {
        let at = node.at();
        let test = self.model(node.test(), Kind::Step, at)?;
        let body = self.steps(line, at);
        Some(Branch { at, test, body })
    }

    fn next_branch(&mut self, depth: usize) -> Option<(&'a Line<'a>, Node<'a>)> {
        let line = self
            .peek()
            .filter(|line| !line.handler && !line.too_deep && line.depth == depth)?;
        let node = grammar::parse(line, Rule::next_branch).ok()?;
        self.next += 1;
        Some((line, node))
    }
}
