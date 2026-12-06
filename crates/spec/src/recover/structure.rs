//! Chooses the depths of significant state lines.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::{
    core::tree::{Block, Facts, Form, Placement},
    problem::ProblemKind,
};

pub(crate) fn indentation(leading: &str, characters: usize) -> usize {
    // Count tabs as two spaces and round down a stray space, without
    // dropping an indented line all the way to the margin.
    ((characters + leading.chars().filter(|&c| c == '\t').count()) / 2).max(1)
}

// Move runs count only significant lines, including repaired lines but not wraps' continuations.
fn starts_run(movement: isize, previous: Option<isize>) -> bool {
    movement != 0 && Some(movement) != previous
}

fn movement(line: Facts, depth: usize) -> isize {
    depth as isize - line.written as isize
}

pub(crate) fn place(lines: &[Facts]) -> Vec<Placement> {
    let mut previous = None;
    lines
        .iter()
        .zip(choose(lines))
        .map(|(&line, depth)| {
            let delta = movement(line, depth);
            let correction = if !line.reported && starts_run(delta, previous) {
                let levels = delta.unsigned_abs();
                Some(if delta < 0 {
                    ProblemKind::IndentedTooFar(levels)
                } else {
                    ProblemKind::IndentedTooLittle(levels)
                })
            } else {
                None
            };
            previous = Some(delta);
            Placement { depth, correction }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    cost: usize,
    moved: usize,
    distance: usize,
}

#[derive(Default)]
struct Prefix {
    rank: Rank,
    depths: Vec<usize>,
}

impl Prefix {
    fn compare(&self, other: &Self, lines: &[Facts]) -> Ordering {
        self.rank.cmp(&other.rank).then_with(|| {
            // Prefer to preserve the earliest line's written depth, then the
            // next line's, and so on. Smaller depths settle exact distance ties.
            let distance = |(line, &depth): (&Facts, &usize)| line.written.abs_diff(depth);
            lines
                .iter()
                .zip(&self.depths)
                .map(distance)
                .cmp(lines.iter().zip(&other.depths).map(distance))
                .then_with(|| self.depths.cmp(&other.depths))
        })
    }
}

struct Step {
    rank: Rank,
    child_of: Option<Block>,
}

impl Step {
    fn advance(
        lines: &[Facts],
        index: usize,
        parents: &[Block],
        depth: usize,
        mut rank: Rank,
    ) -> Option<Self> {
        let line = lines[index];
        let previous = index.checked_sub(1).map(|index| lines[index]);
        let previous_depth = previous.map_or(0, |_| parents.len() + 1);
        if depth == 0 || depth > previous_depth + 1 {
            return None;
        }
        let child_of = if let Some(previous) = previous {
            let form = previous.form(previous_depth);
            let deeper = depth > previous_depth;
            rank.cost += usize::from(form.with_mismatch(deeper));
            if deeper { Some(form.block()?) } else { None }
        } else {
            None
        };
        let parent =
            child_of.or_else(|| depth.checked_sub(2).and_then(|i| parents.get(i).copied()));
        rank.cost += 2 * usize::from(line.misplaced(parent));
        let delta = movement(line, depth);
        if delta != 0 {
            rank.moved += 1;
            rank.distance += delta.unsigned_abs();
            if !line.reported
                && starts_run(delta, previous.map(|line| movement(line, previous_depth)))
            {
                let intact = matches!(
                    line.form(depth),
                    Form::Block { with: true, .. }
                        | Form::SeqFieldBlock
                        | Form::Unrecognized { opens: true }
                ) && lines
                    .get(index + 1)
                    .is_some_and(|next| next.written > line.written);
                rank.cost += 1 + usize::from(intact);
            }
        }
        if index + 1 == lines.len() {
            rank.cost += usize::from(line.form(depth).with_mismatch(false));
        }
        Some(Self { rank, child_of })
    }

    fn place(&self, parents: &mut Vec<Block>, depth: usize) {
        parents.truncate(depth - 1);
        parents.extend(self.child_of);
    }
}

fn choose(lines: &[Facts]) -> Vec<usize> {
    // A flat tree is always possible and costs at most five per line. Try
    // small budgets first so a local correction need not explore trees that
    // disturb much of the section. No candidate within the budget is pruned.
    let mut budget = 1;
    loop {
        if let Some(depths) = within_budget(lines, budget) {
            return depths;
        }
        budget = budget.saturating_mul(2);
    }
}

fn within_budget(lines: &[Facts], budget: usize) -> Option<Vec<usize>> {
    let mut prefixes = HashMap::from([(Vec::new(), Prefix::default())]);
    let mut next = HashMap::<Vec<Block>, Prefix>::new();
    let last_unique = lines.iter().rposition(|line| line.needs_collection);
    for index in 0..lines.len() {
        for (parents, prefix) in prefixes.drain() {
            let max_depth = if index == 0 { 1 } else { parents.len() + 2 };
            for depth in 1..=max_depth {
                let Some(step) = Step::advance(lines, index, &parents, depth, prefix.rank) else {
                    continue;
                };
                if step.rank.cost > budget {
                    continue;
                }
                let mut chosen_parents = parents.clone();
                step.place(&mut chosen_parents, depth);
                if last_unique.is_none_or(|last| last <= index) {
                    // These scopes are interchangeable once no later line needs a collection.
                    chosen_parents.fill(Block::Collection);
                }
                let mut depths = prefix.depths.clone();
                depths.push(depth);
                let candidate = Prefix {
                    rank: step.rank,
                    depths,
                };
                // Current depth (the stack's length) determines the current
                // form and move delta. Only the ancestors' scopes can affect
                // the fit of later lines after a dedent.
                let best = next.entry(chosen_parents).or_insert_with(|| Prefix {
                    rank: Rank {
                        cost: usize::MAX,
                        ..Rank::default()
                    },
                    depths: Vec::new(),
                });
                if candidate.compare(best, lines).is_lt() {
                    *best = candidate;
                }
            }
        }
        if next.is_empty() {
            return None;
        }
        std::mem::swap(&mut prefixes, &mut next);
    }
    prefixes
        .into_values()
        .min_by(|left, right| left.compare(right, lines))
        .map(|prefix| prefix.depths)
}

#[cfg(test)]
mod tests;
