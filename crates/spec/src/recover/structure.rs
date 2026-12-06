//! Chooses the depths of significant state lines.

use std::collections::{HashMap, hash_map::Entry};

use crate::{
    core::tree::{Block, Facts, Form, Placement},
    problem::ProblemKind,
};

pub(crate) fn indentation(leading: &str, characters: usize, unit: usize) -> usize {
    // A tab stands in for a level. Round down without dropping the line to the margin.
    let tabs = leading.chars().filter(|&c| c == '\t').count();
    (tabs + (characters - tabs) / unit).max(1)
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
    distances: usize,
    depths: usize,
    path: Option<usize>,
}

#[derive(Clone, Copy)]
struct Link {
    previous: Option<usize>,
    depth: usize,
}

struct Candidate {
    rank: Rank,
    distances: (usize, usize),
    depths: (usize, usize),
    link: Link,
}

impl Candidate {
    fn order(&self) -> (Rank, (usize, usize), (usize, usize)) {
        (self.rank, self.distances, self.depths)
    }
}

#[derive(Eq, Hash, PartialEq)]
enum Parents {
    // Only depth matters once no later line needs a collection.
    Depth(usize),
    Scopes(Vec<Block>),
}

impl Parents {
    fn len(&self) -> usize {
        match self {
            Self::Depth(len) => *len,
            Self::Scopes(scopes) => scopes.len(),
        }
    }

    fn parent_at(&self, index: usize) -> Option<Block> {
        match self {
            Self::Depth(len) => (index < *len).then_some(Block::Collection),
            Self::Scopes(scopes) => scopes.get(index).copied(),
        }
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
        parents: &Parents,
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
        let parent = child_of.or_else(|| depth.checked_sub(2).and_then(|i| parents.parent_at(i)));
        let misfit = line.misplaced(depth)
            || (line.needs_collection && parent.is_some_and(|scope| scope != Block::Collection));
        rank.cost += 2 * usize::from(misfit);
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

    fn place(&self, parents: &Parents, depth: usize) -> Parents {
        match parents {
            Parents::Scopes(scopes) => {
                let mut chosen = scopes[..scopes.len().min(depth - 1)].to_vec();
                chosen.extend(self.child_of);
                Parents::Scopes(chosen)
            }
            _ => Parents::Depth(depth - 1),
        }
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
    let last_unique = lines.iter().rposition(|line| line.needs_collection);
    let root = if last_unique.is_some() {
        Parents::Scopes(Vec::new())
    } else {
        Parents::Depth(0)
    };
    let mut prefixes = HashMap::from([(root, Prefix::default())]);
    let mut next = HashMap::<Parents, Candidate>::new();
    let mut by_depth: Vec<Option<Candidate>> = Vec::new();
    let mut history: Vec<Link> = Vec::new();
    let mut frontier = Vec::new();
    for index in 0..lines.len() {
        let keep_scopes = last_unique.is_some_and(|last| last > index);
        if !keep_scopes {
            let count = prefixes.keys().map(Parents::len).max()? + 2;
            by_depth.resize_with(count, || None);
        }
        for (parents, prefix) in prefixes.drain() {
            let max_depth = if index == 0 { 1 } else { parents.len() + 2 };
            for depth in 1..=max_depth {
                let Some(step) = Step::advance(lines, index, &parents, depth, prefix.rank) else {
                    continue;
                };
                if step.rank.cost > budget {
                    continue;
                }
                let candidate = Candidate {
                    rank: step.rank,
                    distances: (prefix.distances, lines[index].written.abs_diff(depth)),
                    depths: (prefix.depths, depth),
                    link: Link {
                        previous: prefix.path,
                        depth,
                    },
                };
                // Only the current depth and ancestor scopes affect later costs.
                if keep_scopes {
                    match next.entry(step.place(&parents, depth)) {
                        Entry::Vacant(entry) => {
                            entry.insert(candidate);
                        }
                        Entry::Occupied(mut entry) if candidate.order() < entry.get().order() => {
                            entry.insert(candidate);
                        }
                        _ => {}
                    }
                } else {
                    let best = &mut by_depth[depth - 1];
                    if best
                        .as_ref()
                        .is_none_or(|best| candidate.order() < best.order())
                    {
                        *best = Some(candidate);
                    }
                }
            }
        }
        frontier.extend(next.drain());
        frontier.extend(
            by_depth
                .iter_mut()
                .enumerate()
                .filter_map(|(depth, best)| Some((Parents::Depth(depth), best.take()?))),
        );
        if frontier.is_empty() {
            return None;
        }
        // Lexicographic order of the full distance sequence comes before
        // lexicographic order of depths. Rank them separately so a depth tie
        // at an earlier line cannot take precedence over a later distance.
        frontier.sort_unstable_by_key(|(_, candidate)| (candidate.distances, candidate.depths));
        let mut previous = None;
        let (mut distances, mut depths) = (0, 0);
        for (parents, candidate) in frontier.drain(..) {
            if let Some((last_distances, last_depths)) = previous {
                if last_distances != candidate.distances {
                    distances += 1;
                    depths = 0;
                } else if last_depths != candidate.depths {
                    depths += 1;
                }
            }
            previous = Some((candidate.distances, candidate.depths));
            let path = Some(history.len());
            history.push(candidate.link);
            prefixes.insert(
                parents,
                Prefix {
                    rank: candidate.rank,
                    distances,
                    depths,
                    path,
                },
            );
        }
    }
    let best = prefixes
        .into_values()
        .min_by_key(|prefix| (prefix.rank, prefix.distances, prefix.depths))?;
    let mut depths = Vec::with_capacity(lines.len());
    let mut path = best.path;
    while let Some(index) = path {
        let link = history[index];
        depths.push(link.depth);
        path = link.previous;
    }
    depths.reverse();
    Some(depths)
}

#[cfg(test)]
mod tests;
