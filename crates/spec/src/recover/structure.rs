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
    fn new(prefix: &Prefix, rank: Rank, written: usize, depth: usize) -> Self {
        Self {
            rank,
            distances: (prefix.distances, written.abs_diff(depth)),
            depths: (prefix.depths, depth),
            link: Link {
                previous: prefix.path,
                depth,
            },
        }
    }

    fn order(&self) -> (Rank, (usize, usize), (usize, usize)) {
        (self.rank, self.distances, self.depths)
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
    ) -> Self {
        let line = lines[index];
        let previous = index.checked_sub(1).map(|index| lines[index]);
        let previous_depth = previous.map_or(0, |_| parents.len() + 1);
        let child_of = if let Some(previous) = previous {
            let form = previous.form(previous_depth);
            let deeper = depth > previous_depth;
            rank.cost += usize::from(form.with_mismatch(deeper));
            if deeper { form.block() } else { None }
        } else {
            None
        };
        let parent =
            child_of.or_else(|| depth.checked_sub(2).and_then(|i| parents.get(i).copied()));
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
        Self { rank, child_of }
    }

    fn place(&self, parents: &[Block], depth: usize) -> Vec<Block> {
        let mut chosen = parents[..parents.len().min(depth - 1)].to_vec();
        chosen.extend(self.child_of);
        chosen
    }
}

fn max_depth(lines: &[Facts], index: usize, parents: &[Block]) -> usize {
    if index == 0 {
        return 1;
    }
    let previous = parents.len() + 1;
    previous + usize::from(lines[index - 1].form(previous).block().is_some())
}

fn choose(lines: &[Facts]) -> Vec<usize> {
    let mut prefixes = HashMap::from([(Vec::new(), Prefix::default())]);
    let mut next = HashMap::<Vec<Block>, Candidate>::new();
    let mut history: Vec<Link> = Vec::new();
    let mut frontier = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let shallowest = line.written.saturating_sub(2).max(1);
        let deepest = line.written + 2;
        for (parents, prefix) in &prefixes {
            for depth in shallowest..=deepest.min(max_depth(lines, index, parents)) {
                let step = Step::advance(lines, index, parents, depth, prefix.rank);
                let candidate = Candidate::new(prefix, step.rank, line.written, depth);
                // Only the current depth and ancestor scopes affect later costs.
                match next.entry(step.place(parents, depth)) {
                    Entry::Vacant(entry) => {
                        entry.insert(candidate);
                    }
                    Entry::Occupied(mut entry) if candidate.order() < entry.get().order() => {
                        entry.insert(candidate);
                    }
                    _ => {}
                }
            }
        }
        if next.is_empty() {
            // An impossible jump leaves no depth in the window. Keep the best
            // prefix, place this line as deep as it can go, then resume the search.
            if let Some((parents, prefix)) = prefixes
                .iter()
                .min_by_key(|(_, p)| (p.rank, p.distances, p.depths))
            {
                let depth = max_depth(lines, index, parents);
                let step = Step::advance(lines, index, parents, depth, prefix.rank);
                next.insert(
                    step.place(parents, depth),
                    Candidate::new(prefix, step.rank, line.written, depth),
                );
            }
        }
        prefixes.clear();
        frontier.extend(next.drain());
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
    let mut path = prefixes
        .into_values()
        .min_by_key(|prefix| (prefix.rank, prefix.distances, prefix.depths))
        .and_then(|best| best.path);
    let mut depths = Vec::with_capacity(lines.len());
    while let Some(index) = path {
        let link = history[index];
        depths.push(link.depth);
        path = link.previous;
    }
    depths.reverse();
    depths
}

#[cfg(test)]
mod tests;
