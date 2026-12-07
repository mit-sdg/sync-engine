use crate::checked::{Expr, Expression};

pub(crate) fn ordered<S, I, V>(
    mut scope: S,
    parts: I,
    mut evaluate: impl FnMut(&mut S, I::Item) -> V,
) -> impl Iterator<Item = V>
where
    I: IntoIterator,
{
    parts
        .into_iter()
        .map(move |part| evaluate(&mut scope, part))
}

pub(crate) fn branches<'a, S: Clone>(
    condition: &'a Expr,
    scope: S,
    evaluate: &mut impl FnMut(&'a Expr, S) -> (S, S),
    merge: fn(&mut S, S),
) -> (S, S) {
    match &condition.form {
        Expression::And(parts) | Expression::Or(parts) => short_circuit(
            parts,
            matches!(condition.form, Expression::And(_)),
            scope,
            |part, scope| branches(part, scope, evaluate, merge),
            merge,
        ),
        Expression::Not { count, operand } => {
            let (yes, no) = branches(operand, scope, evaluate, merge);
            if count.is_multiple_of(2) {
                (yes, no)
            } else {
                (no, yes)
            }
        }
        _ => evaluate(condition, scope),
    }
}

pub(crate) fn short_circuit<S: Clone, T>(
    parts: impl IntoIterator<Item = T>,
    and: bool,
    mut continuing: S,
    mut evaluate: impl FnMut(T, S) -> (S, S),
    merge: fn(&mut S, S),
) -> (S, S) {
    let mut stopped = None;
    for part in parts {
        let (yes, no) = evaluate(part, continuing);
        let (next, end) = if and { (yes, no) } else { (no, yes) };
        if let Some(stopped) = &mut stopped {
            merge(stopped, end);
        } else {
            stopped = Some(end);
        }
        continuing = next;
    }
    let stopped = stopped.unwrap_or_else(|| continuing.clone());
    if and {
        (continuing, stopped)
    } else {
        (stopped, continuing)
    }
}
