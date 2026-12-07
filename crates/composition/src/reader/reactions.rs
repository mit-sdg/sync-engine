use super::{Kind, Line, Node, Position, Reader, Rule};
use crate::written::*;

impl<'a> Reader<'a, '_> {
    pub(super) fn reaction(&mut self, header: &'a Line<'a>, reaction: &mut Reaction) {
        let mut last = 0;
        let mut has_trigger = false;
        let mut has_then = false;
        while let Some(line) = self.take(header.depth + 1) {
            let Some(section) = self
                .parse(line, Rule::section_line, Kind::ReactionSection)
                .and_then(Node::first)
            else {
                self.skip_body(line.depth);
                continue;
            };
            let at = section.at();
            let rule = section.rule();
            let inline = section.first();
            let rank = match rule {
                Rule::when_section | Rule::after_section => 1,
                Rule::where_section => 2,
                _ => 3,
            };
            if rank <= last {
                self.error(Kind::SectionOrder, at);
                self.skip_body(line.depth);
                continue;
            }
            last = rank;

            match rule {
                Rule::when_section | Rule::after_section => {
                    self.handlers(false);
                    has_trigger = true;
                    reaction.trigger = if let Some(node) = inline {
                        self.no_body(line.depth);
                        self.model(node.trigger(rule), Kind::Trigger, at)
                    } else {
                        self.triggers(line, rule, at)
                    };
                }
                Rule::where_section => {
                    self.handlers(false);
                    reaction.where_ = if let Some(node) = inline {
                        self.no_body(line.depth);
                        self.model(node.fact(None), Kind::Fact, at)
                            .into_iter()
                            .collect()
                    } else {
                        self.facts(line, at)
                    };
                }
                Rule::then_section => {
                    has_then = true;
                    reaction.then = if let Some(node) = inline {
                        self.step(line, node).into_iter().collect()
                    } else {
                        self.handlers(false);
                        self.steps(line, at)
                    };
                }
                _ => {}
            }
        }
        if !has_trigger {
            self.error(Kind::MissingTrigger, reaction.name.at);
        }
        if !has_then {
            self.error(Kind::MissingThen, reaction.name.at);
        }
    }

    fn triggers(
        &mut self,
        section: &Line<'_>,
        rule: Rule,
        at: Position,
    ) -> Option<Located<Trigger>> {
        if !self.open_body(section, at) {
            return None;
        }
        let line = self.take(section.depth + 1)?;
        let line_rule = if rule == Rule::after_section {
            Rule::after_line
        } else {
            Rule::when_line
        };
        let trigger = self.read_line(line, line_rule, Kind::Trigger, |node| node.trigger(rule));
        self.handlers(false);
        self.no_body(line.depth);
        while let Some(extra) = self.take(section.depth + 1) {
            self.error(Kind::Trigger, extra.position(0));
            self.skip_body(extra.depth);
        }
        trigger
    }

    fn facts(&mut self, section: &Line<'_>, at: Position) -> Vec<Fact> {
        let mut facts = Vec::new();
        if self.open_body(section, at) {
            while let Some(line) = self.take(section.depth + 1) {
                if let Some(fact) =
                    self.read_line(line, Rule::fact_line, Kind::Fact, |node| node.fact(None))
                {
                    facts.push(fact);
                }
                self.handlers(false);
                self.no_body(line.depth);
            }
        }
        facts
    }
}
