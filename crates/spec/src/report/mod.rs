//! Chooses which raw problems to show and renders them as diagnostics.

mod diagnostic;
mod messages;

pub use diagnostic::{Diagnostic, Kind, Severity};

use std::collections::HashSet;

use crate::problem::{MissingSubset, Problem, ProblemKind::*};

pub(crate) fn diagnostics(problems: Vec<Problem>) -> Vec<Diagnostic> {
    let member_hint = singular_hint(&problems).map(str::to_owned);
    let mut error_lines = HashSet::new();
    let mut diagnostics = Vec::new();
    for problem in problems {
        // A missing section is not a mistake on the header line itself.
        let missing_section = matches!(problem.what, MissingSection(_));
        let diagnostic = messages::diagnostic(problem.at, problem.what, member_hint.as_deref());
        if missing_section
            || diagnostic.severity != Severity::Error
            || error_lines.insert(problem.at.line)
        {
            diagnostics.push(diagnostic);
        }
    }
    diagnostics.retain(|d| d.severity != Severity::Warning || !error_lines.contains(&d.at.line));
    diagnostics.sort_by_key(|d| d.at);
    diagnostics
}

fn singular_hint(problems: &[Problem]) -> Option<&str> {
    let mut missing = problems
        .iter()
        .filter(|p| matches!(p.what, MissingSetSingular(..)));
    let declaration = missing.next()?;
    if missing.next().is_some() {
        return None;
    }
    let mut uses = problems
        .iter()
        .filter(|p| p.at.line > declaration.at.line)
        .filter_map(|p| match &p.what {
            UnknownSubsetSet(member, false)
            | UnknownSubsetMember(_, member, MissingSubset::Member)
            | UnknownContainmentMember(member) => Some(member.as_str()),
            _ => None,
        });
    let member = uses.next()?;
    uses.all(|other| other == member).then_some(member)
}
