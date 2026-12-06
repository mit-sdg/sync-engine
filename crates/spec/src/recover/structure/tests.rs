use super::{Block, Facts, Form, Rank, choose};

// Score whole assignments independently of the prefix transitions used by the DP.
fn score(lines: &[Facts], depths: &[usize]) -> Option<(Rank, Vec<usize>)> {
    let mut rank = Rank::default();
    let mut moves = Vec::new();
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
        let form = here.or(anywhere).unwrap_or(Form::Unrecognized {
            opens: line.ends_with,
        });
        let child = depths.get(index + 1).is_some_and(|&next| next > depth);
        let (opens, scope) = match form {
            Form::Block { scope, with } => {
                rank.cost += usize::from(with != child);
                (with, Some(scope))
            }
            Form::SeqFieldBlock => (true, Some(Block::Collection)),
            Form::Unrecognized { opens } => (opens, opens.then_some(Block::Collection)),
            Form::Leaf => (false, None),
        };
        stack.push(scope);
        let movement = depth as isize - line.written as isize;
        moves.push(movement.unsigned_abs());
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
    Some((rank, moves))
}

fn assignments(
    lines: &[Facts],
    depths: &mut Vec<usize>,
    best: &mut Option<(Rank, Vec<usize>, Vec<usize>)>,
) {
    if depths.len() == lines.len() {
        if let Some((rank, moves)) = score(lines, depths) {
            let candidate = (rank, moves, depths.clone());
            if best.as_ref().is_none_or(|best| candidate < *best) {
                *best = Some(candidate);
            }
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
fn chosen_depths_match_exhaustive_search() {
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
                    ends_with: with,
                }
            })
            .collect();
        let mut best = None;
        assignments(&lines, &mut Vec::new(), &mut best);
        // Cases with no assignment in the window use the reader's forced-jump fallback.
        if let Some((_, _, depths)) = best {
            assert_eq!(choose(&lines), depths, "{lines:?}");
            compared += 1;
        }
    }
}

#[test]
fn the_window_can_move_an_intact_block_two_levels_in() {
    let lines = [
        Facts {
            written: 1,
            reported: false,
            top: Some(Form::Block {
                scope: Block::Other,
                with: true,
            }),
            member: None,
            needs_collection: false,
            ends_with: true,
        },
        Facts {
            written: 0,
            reported: false,
            top: None,
            member: Some(Form::Block {
                scope: Block::Collection,
                with: true,
            }),
            needs_collection: false,
            ends_with: true,
        },
        Facts {
            written: 1,
            reported: false,
            top: None,
            member: Some(Form::Leaf),
            needs_collection: true,
            ends_with: false,
        },
    ];
    let mut best = None;
    assignments(&lines, &mut Vec::new(), &mut best);
    assert_eq!(best.unwrap().2, [1, 2, 3]);
    assert_eq!(choose(&lines), [1, 2, 3]);
}
