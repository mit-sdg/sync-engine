//! Keeps the generated helper set small and marks unused local bindings.

use std::collections::{HashMap, HashSet};

pub(super) fn prelude(body: &str) -> String {
    let template = include_str!("prelude.rs.txt");
    let mut blocks: Vec<(&str, &str)> = Vec::new();
    let mut current = "";
    let mut start = 0;
    let mut offset = 0;
    for line in template.split_inclusive('\n') {
        if let Some(names) = line
            .strip_prefix("// used: ")
            .or_else(|| (line == "// always\n").then_some(""))
        {
            if offset > start {
                blocks.push((current, &template[start..offset]));
            }
            current = names.trim();
            start = offset + line.len();
        }
        offset += line.len();
    }
    blocks.push((current, &template[start..]));
    let mut used: HashSet<_> = identifiers(body).map(|(_, word)| word).collect();
    let mut selected = vec![false; blocks.len()];
    loop {
        let mut changed = false;
        for (index, (names, source)) in blocks.iter().enumerate() {
            if !selected[index]
                && (names.is_empty() || names.split_whitespace().any(|name| used.contains(name)))
            {
                selected[index] = true;
                used.extend(identifiers(source).map(|(_, word)| word));
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    blocks
        .into_iter()
        .zip(selected)
        .filter(|(_, keep)| *keep)
        .map(|((_, body), _)| body)
        .collect::<Vec<_>>()
        .join("\n")
}

fn identifiers(source: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut chars = source.char_indices().peekable();
    std::iter::from_fn(move || {
        while let Some((offset, ch)) = chars.next() {
            if ch == '"' {
                while let Some((_, quoted)) = chars.next() {
                    match quoted {
                        '\\' => {
                            chars.next();
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            } else if ch == '/' && chars.next_if(|(_, next)| *next == '/').is_some() {
                for (_, ch) in chars.by_ref() {
                    if ch == '\n' {
                        break;
                    }
                }
            } else if ch == '_' || unicode_ident::is_xid_start(ch) {
                while chars
                    .next_if(|(_, ch)| unicode_ident::is_xid_continue(*ch))
                    .is_some()
                {}
                let end = chars.peek().map_or(source.len(), |(end, _)| *end);
                return Some((offset, &source[offset..end]));
            }
        }
        None
    })
}

pub(super) fn parameter(name: &str, body: &str) -> String {
    if identifiers(body).any(|(_, word)| word == name.trim_start_matches("r#")) {
        name.into()
    } else {
        format!("_{}", name.trim_start_matches("r#"))
    }
}

pub(super) fn mark_unused_locals(body: &mut String, locals: impl Iterator<Item = String>) {
    let mut references: HashMap<_, _> = locals.map(|name| (name, None)).collect();
    for (at, word) in identifiers(body) {
        if let Some(position) = references.get_mut(word) {
            *position = Some(if position.is_none() { at } else { usize::MAX });
        }
    }
    let mut edits: Vec<_> = references
        .into_iter()
        .filter_map(|(name, position)| {
            let position = position.filter(|&at| at != usize::MAX)?;
            // Do not rewrite a field label or a local from an enclosing scope.
            let left = body[..position].trim_end();
            if left.ends_with("let") || left.ends_with("Some(") || left.ends_with("for") {
                Some((position, name.starts_with('_')))
            } else {
                None
            }
        })
        .collect();
    edits.sort_unstable_by_key(|&(at, _)| std::cmp::Reverse(at));
    for (at, prefixed) in edits {
        if !prefixed {
            body.insert(at, '_');
        }
    }
}
