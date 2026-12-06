//! Chooses the depths of significant state lines.

use std::cmp::Ordering;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Block {
    Collection,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Form {
    Leaf,
    Block { scope: Block, with: bool },
    SeqFieldBlock,
    Unrecognized { opens: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BlockCorrection {
    EmptyWith,
    MissingWith,
    SeqFieldBlock,
}

impl Form {
    pub(super) fn block(self) -> Option<Block> {
        match self {
            Self::Block { scope, .. } => Some(scope),
            // A rejected opener must not make its children misfit just
            // because the owner's collection status is wrong or unknown.
            Self::SeqFieldBlock | Self::Unrecognized { opens: true } => Some(Block::Collection),
            Self::Leaf | Self::Unrecognized { opens: false } => None,
        }
    }

    fn opens(self) -> bool {
        matches!(
            self,
            Self::Block { with: true, .. }
                | Self::SeqFieldBlock
                | Self::Unrecognized { opens: true }
        )
    }

    pub(super) fn correction(self, has_children: bool) -> Option<BlockCorrection> {
        match self {
            Self::Block { with: true, .. } if !has_children => Some(BlockCorrection::EmptyWith),
            Self::Block { with: false, .. } if has_children => Some(BlockCorrection::MissingWith),
            Self::SeqFieldBlock => Some(BlockCorrection::SeqFieldBlock),
            _ => None,
        }
    }

    fn cost(self, has_children: bool) -> usize {
        usize::from(matches!(
            self.correction(has_children),
            Some(BlockCorrection::EmptyWith | BlockCorrection::MissingWith)
        ))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Facts {
    pub written: usize,
    pub reported: bool,
    pub top: Option<Form>,
    pub member: Option<Form>,
    pub needs_collection: bool,
    pub ends_with: bool,
}

impl Facts {
    pub(super) fn form(self, depth: usize) -> Form {
        let (here, elsewhere) = if depth == 1 {
            (self.top, self.member)
        } else {
            (self.member, self.top)
        };
        here.or(elsewhere).unwrap_or(Form::Unrecognized {
            opens: self.ends_with,
        })
    }

    pub(super) fn misplaced(self, parent: Option<Block>) -> bool {
        match parent {
            None => self.top.is_none() && self.member.is_some(),
            Some(scope) => {
                self.member.is_none() && self.top.is_some()
                    || self.needs_collection && scope != Block::Collection
            }
        }
    }

    fn movement(self, depth: usize) -> isize {
        depth as isize - self.written as isize
    }
}

// Move runs count only significant lines, including repaired lines but not wraps' continuations.
fn starts_run(movement: isize, previous: Option<isize>) -> bool {
    movement != 0 && Some(movement) != previous
}

pub(super) fn starts_move(lines: &[Facts], index: usize, depths: &[usize]) -> bool {
    let previous = index.checked_sub(1).map(|i| lines[i].movement(depths[i]));
    starts_run(lines[index].movement(depths[index]), previous)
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
            rank.cost += form.cost(deeper);
            if deeper { Some(form.block()?) } else { None }
        } else {
            None
        };
        let parent =
            child_of.or_else(|| depth.checked_sub(2).and_then(|i| parents.get(i).copied()));
        rank.cost += 2 * usize::from(line.misplaced(parent));
        let movement = line.movement(depth);
        if movement != 0 {
            rank.moved += 1;
            rank.distance += movement.unsigned_abs();
            if !line.reported
                && starts_run(movement, previous.map(|line| line.movement(previous_depth)))
            {
                let intact = line.form(depth).opens()
                    && lines
                        .get(index + 1)
                        .is_some_and(|next| next.written > line.written);
                rank.cost += 1 + usize::from(intact);
            }
        }
        if index + 1 == lines.len() {
            rank.cost += line.form(depth).cost(false);
        }
        Some(Self { rank, child_of })
    }

    fn place(&self, parents: &mut Vec<Block>, depth: usize) {
        parents.truncate(depth - 1);
        parents.extend(self.child_of);
    }
}

pub(super) fn choose(lines: &[Facts]) -> Vec<usize> {
    if as_written(lines) {
        return lines.iter().map(|line| line.written).collect();
    }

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

fn as_written(lines: &[Facts]) -> bool {
    let mut parents = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some(step) = Step::advance(lines, index, &parents, line.written, Rank::default())
        else {
            return false;
        };
        if step.rank.cost != 0 {
            return false;
        }
        step.place(&mut parents, line.written);
    }
    true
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
