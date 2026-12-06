//! Rust identifiers derived from checked SSF names.

use std::collections::HashSet;

use unicode_ident::{is_xid_continue, is_xid_start};
use unicode_normalization::UnicodeNormalization;

#[derive(Default)]
pub(crate) struct Names(HashSet<String>);

impl Names {
    pub(crate) fn claim(&mut self, preferred: &str) -> String {
        let name = identifier(preferred);
        if self.0.insert(name.clone()) {
            return name;
        }
        // SSF does not check collisions between names synthesized by codegen.
        let separator = if preferred.starts_with(char::is_uppercase) {
            ""
        } else {
            "_"
        };
        let mut number = 2;
        loop {
            let name = identifier(&format!("{preferred}{separator}{number}"));
            if self.0.insert(name.clone()) {
                return name;
            }
            number += 1;
        }
    }
}

pub(crate) fn module(concept: &str) -> String {
    identifier(&snake(concept))
}

pub(crate) fn snake(name: &str) -> String {
    let mut snake = String::new();
    let mut previous = None;
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_uppercase()
            && previous.is_some_and(|p: char| {
                p.is_lowercase()
                    || p.is_numeric()
                    || p.is_uppercase() && chars.peek().is_some_and(|next| next.is_lowercase())
            })
        {
            snake.push('_');
        }
        snake.extend(c.to_lowercase());
        // Combining marks belong to the preceding letter when finding word boundaries.
        if c == '_' || c.is_alphanumeric() {
            previous = Some(c);
        }
    }
    snake
}

pub(crate) fn identifier(name: &str) -> String {
    let name: String = name.nfc().collect();
    if !name.starts_with(is_xid_start) || !name.chars().all(is_xid_continue) {
        // A leading underscore distinguishes this spelling from any SSF name.
        // Escape literal underscores too, so the encoding can be reversed.
        let mut escaped = String::from("_ssf");
        for c in name.chars() {
            if c != '_' && is_xid_continue(c) {
                escaped.push(c);
            } else {
                use std::fmt::Write;
                let _ = write!(escaped, "_{:x}_", u32::from(c));
            }
        }
        return escaped;
    }
    match name.as_str() {
        "crate" | "self" | "Self" | "super" => format!("_{name}"),
        "abstract" | "as" | "async" | "await" | "become" | "box" | "break" | "const"
        | "continue" | "do" | "dyn" | "else" | "enum" | "extern" | "false" | "final" | "fn"
        | "for" | "gen" | "if" | "impl" | "in" | "let" | "loop" | "macro" | "match" | "mod"
        | "move" | "mut" | "override" | "priv" | "pub" | "ref" | "return" | "static" | "struct"
        | "trait" | "true" | "try" | "type" | "typeof" | "union" | "unsafe" | "unsized" | "use"
        | "virtual" | "where" | "while" | "yield" | "macro_rules" | "raw" | "safe" => {
            format!("r#{name}")
        }
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::identifier;

    #[test]
    fn rust_2024_keywords_are_raw_when_rust_allows_it() {
        let raw = "as break const continue else enum extern false fn for if impl in let loop match mod move mut pub ref return static struct trait true type unsafe use where while async await dyn abstract become box do final gen macro override priv try typeof unsized virtual yield macro_rules raw safe union";
        for keyword in raw.split_whitespace() {
            assert_eq!(identifier(keyword), format!("r#{keyword}"));
        }
        // Rust rejects these four even with the raw identifier prefix.
        for keyword in ["crate", "self", "Self", "super"] {
            assert_eq!(identifier(keyword), format!("_{keyword}"));
        }
    }
}
