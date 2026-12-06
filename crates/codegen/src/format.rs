//! Layout shared by the generated Rust items.

use std::fmt::Write;

pub(crate) fn indent(out: &mut String, body: &str) {
    for line in body.lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            let _ = writeln!(out, "    {line}");
        }
    }
}

pub(crate) fn method(out: &mut String, signature: &str, body: &str) {
    let mut item = String::new();
    if signature.ends_with(" -> bool") && !signature.starts_with("contains(") {
        item.push_str("#[must_use]\n");
    }
    function(&mut item, &format!("pub fn {signature}"), body);
    indent(out, &item);
}

pub(crate) fn function(out: &mut String, head: &str, body: &str) {
    // Leave room for the containing module and, on methods, the impl block.
    if head.chars().count() + 14 > 100
        && let Some(open) = head.find('(')
    {
        let mut depth = 0;
        let mut start = open + 1;
        let _ = writeln!(out, "{}(", &head[..open]);
        for (i, c) in head.char_indices().skip_while(|(i, _)| *i <= open) {
            match c {
                '(' | '<' => depth += 1,
                ')' if depth == 0 => {
                    if start < i {
                        let _ = writeln!(out, "    {},", head[start..i].trim());
                    }
                    let _ = writeln!(out, "{} {{", &head[i..]);
                    break;
                }
                ')' | '>' => depth -= 1,
                ',' if depth == 0 => {
                    let _ = writeln!(out, "    {},", head[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
    } else {
        let _ = writeln!(out, "{head} {{");
    }
    indent(out, body);
    out.push_str("}\n");
}

pub(crate) fn chain(receiver: &str, calls: &[&str]) -> String {
    let inline = format!("{receiver}{}", calls.join(""));
    if inline.chars().count() <= 84 {
        inline
    } else {
        format!("{receiver}\n    {}", calls.join("\n    "))
    }
}
