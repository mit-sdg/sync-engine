use super::{Block, Facts, Form, Rank, choose};

// Score whole assignments independently of the prefix transitions used by the DP.
fn score(lines: &[Facts], depths: &[usize]) -> Option<Rank> {
    let mut rank = Rank::default();
    let mut previous_move = 0;
    let mut stack = Vec::new();
    for (index, (line, &depth)) in lines.iter().zip(depths).enumerate() {
        if depth == 0 || depth > stack.len() + 1 {
            return None;
        }
        stack.truncate(depth - 1);
        let parent: Option<Option<Block>> = stack.last().copied();
        if parent == Some(None) {
            return None;
        }
        let here = if depth == 1 { line.top } else { line.member };
        let anywhere = line.top.or(line.member);
        if (here.is_none() && anywhere.is_some())
            || (depth > 1 && line.needs_collection && parent.flatten() != Some(Block::Collection))
        {
            rank.cost += 2;
        }
        let form = here.or(anywhere).unwrap_or(Form::Unrecognized);
        let child = depths.get(index + 1).is_some_and(|&next| next > depth);
        let (opens, scope) = match form {
            Form::Block { scope, with } => {
                rank.cost += usize::from(with != child);
                (with, Some(scope))
            }
            Form::SeqFieldBlock => (true, Some(Block::Collection)),
            Form::Unrecognized => {
                let deeper = lines
                    .get(index + 1)
                    .is_some_and(|next| next.written > line.written);
                (false, deeper.then_some(Block::Collection))
            }
            Form::Leaf => (false, None),
        };
        stack.push(scope);
        let movement = depth as isize - line.written as isize;
        if movement != 0 {
            rank.moved += 1;
            rank.distance += movement.unsigned_abs();
            if movement != previous_move && !line.reported {
                let intact = opens
                    && lines
                        .get(index + 1)
                        .is_some_and(|next| next.written > line.written);
                rank.cost += if intact { 2 } else { 1 };
            }
        }
        previous_move = movement;
    }
    Some(rank)
}

fn assignments(lines: &[Facts], depths: &mut Vec<usize>, best: &mut Option<Rank>) {
    if depths.len() == lines.len() {
        if let Some(rank) = score(lines, depths)
            && best.is_none_or(|best| rank < best)
        {
            *best = Some(rank);
        }
    } else {
        let written = lines[depths.len()].written;
        for depth in 1..=depths.last().copied().unwrap_or(0) + 1 {
            if depth.abs_diff(written) > 2 {
                continue;
            }
            depths.push(depth);
            assignments(lines, depths, best);
            depths.pop();
        }
    }
}

#[test]
fn chosen_rank_matches_exhaustive_search() {
    let mut rng = 0x7b45_ce79_d123_b023_u64;
    let mut random = |max| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng as usize) % max
    };
    let mut compared = 0;
    while compared < 2_000 {
        let lines: Vec<_> = (0..random(8))
            .map(|_| {
                let with = random(2) == 0;
                let set = Form::Block {
                    scope: Block::Collection,
                    with,
                };
                let singleton = Form::Block {
                    scope: Block::Other,
                    with,
                };
                let leaf = Some(Form::Leaf);
                let (top, member, needs_collection) = match random(10) {
                    0 => (Some(set), Some(set), false),
                    1 => (Some(singleton), if with { None } else { leaf }, false),
                    2 => (Some(set), None, false),
                    3 => (None, Some(set), false),
                    4 => (None, leaf, true),
                    5 => (None, leaf, false),
                    6 => (leaf, None, false),
                    7 => (leaf, leaf, false),
                    8 => (None, Some(Form::SeqFieldBlock), false),
                    _ => (None, None, false),
                };
                Facts {
                    written: random(7),
                    reported: random(4) == 0,
                    top,
                    member,
                    needs_collection,
                }
            })
            .collect();
        let mut best = None;
        assignments(&lines, &mut Vec::new(), &mut best);
        // Cases with no assignment in the window use the reader's forced-jump fallback.
        if let Some(rank) = best {
            let chosen = choose(&lines);
            assert_eq!(chosen.len(), lines.len());
            assert_eq!(score(&lines, &chosen), Some(rank), "{lines:?}");
            compared += 1;
        }
    }
}
