//! Chooses which raw problems to show and renders them as diagnostics.

mod diagnostic;
mod messages;

pub use diagnostic::{Diagnostic, Kind, Severity};

use std::collections::HashSet;

use crate::problem::{Key, Problem, ProblemKind};

pub(crate) fn diagnostics(problems: Vec<Problem>) -> Vec<Diagnostic> {
    let mut missing_singulars = problems
        .iter()
        .filter(|problem| matches!(problem.what, ProblemKind::MissingSetSingular(..)));
    let member_hint = if missing_singulars.next().is_some() && missing_singulars.next().is_none() {
        sole_undeclared_member(&problems).map(str::to_owned)
    } else {
        None
    };
    let mut failed = HashSet::new();
    let mut error_lines = HashSet::new();
    let mut diagnostics = Vec::new();
    for problem in problems {
        let explained = !problem.needs.is_empty()
            && problem
                .needs
                .iter()
                .all(|key| key.matches(&|key| failed.contains(key)));
        failed.extend(problem.declares);
        if !explained {
            let diagnostic = messages::diagnostic(problem.at, problem.what, member_hint.as_deref());
            if diagnostic.severity != Severity::Error || error_lines.insert(problem.at.line) {
                diagnostics.push(diagnostic);
            }
        }
    }
    diagnostics.retain(|d| d.severity != Severity::Warning || !error_lines.contains(&d.at.line));
    diagnostics.sort_by_key(|d| d.at);
    diagnostics
}

fn sole_undeclared_member(problems: &[Problem]) -> Option<&str> {
    let mut uses = problems
        .iter()
        .flat_map(|problem| &problem.needs)
        .filter_map(Key::written_member_need);
    let first = uses.next()?;
    uses.all(|word| word == first).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Position,
        problem::{Key, ProblemKind::*},
    };

    #[test]
    fn hidden_problems_declare_names_and_all_needs_must_be_explained() {
        let at = |line| Position { line, column: 1 };
        let flags = Key::Set("Flags".into());
        let flag = Key::Member("Flag".into());
        let open = Key::Classification("Open".into());
        let other = Key::Set("Other".into());
        let mut rejected = DuplicateMemberType("Flag".into()).at(at(1));
        rejected.declares.push(flags.clone());
        let mut explained = UnknownSubsetSet("Flags".into(), true)
            .at(at(2))
            .needing(flags);
        explained.declares.push(flag.clone());
        let mut hidden_on_line = DuplicateField("open".into()).at(at(3));
        hidden_on_line.declares.push(open.clone());
        let mut late =
            MissingSetSingular("Other".into(), crate::written::Collection::Set).at(at(1));
        late.declares.push(other.clone());
        // An earlier source position does not explain an already emitted
        // problem. Also, one failed need is not enough to hide it.
        let problems = vec![
            KeywordLikeField("optinal".into(), "optional".into()).at(at(1)),
            rejected,
            explained,
            MissingWith.at(at(3)),
            hidden_on_line,
            UnavailableType("Open Flag".into())
                .at(at(4))
                .needing(open)
                .needing(flag.clone()),
            UnknownSubsetMember("Open".into(), "Flag".into())
                .at(at(5))
                .needing(other.clone())
                .needing(flag),
            late,
        ];
        let kinds: Vec<_> = diagnostics(problems)
            .into_iter()
            .map(|p| (p.at.line, p.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                (1, Kind::DuplicateMemberType),
                (3, Kind::MissingWith),
                (5, Kind::UnknownSubsetMember)
            ]
        );
    }
}
