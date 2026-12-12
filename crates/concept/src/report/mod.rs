//! Selects diagnostics and supplies their wording.

mod diagnostic;
mod messages;

pub use diagnostic::{Diagnostic, Kind};

use std::collections::HashSet;

use crate::Severity;
use crate::problem::{MissingSubset, Problem, ProblemKind::*};
use diagnostic::ErrorFamily;

pub(crate) fn diagnostics(problems: Vec<Problem>) -> Vec<Diagnostic> {
    let member_hint = singular_hint(&problems).map(str::to_owned);
    let mut indentation_errors = HashSet::new();
    let mut content_errors = HashSet::new();
    let mut diagnostics = Vec::new();
    for problem in problems {
        // A missing section is not a mistake on the header line itself.
        let missing_section = matches!(problem.what, MissingSection(_));
        let diagnostic = messages::diagnostic(problem.at, problem.what, member_hint.as_deref());
        let errors = match diagnostic.kind.error_family() {
            ErrorFamily::Indentation => &mut indentation_errors,
            ErrorFamily::Content => &mut content_errors,
        };
        if missing_section
            || diagnostic.severity != Severity::Error
            || errors.insert(problem.at.line)
        {
            diagnostics.push(diagnostic);
        }
    }
    diagnostics.retain(|d| {
        d.severity != Severity::Warning
            || (!indentation_errors.contains(&d.at.line) && !content_errors.contains(&d.at.line))
    });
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
            | UnknownSubsetMember(_, member, MissingSubset::Member) => Some(member.as_str()),
            _ => None,
        });
    let member = uses.next()?;
    uses.all(|other| other == member).then_some(member)
}
