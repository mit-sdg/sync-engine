pub(super) fn html(source: &str) -> String {
    let mut output = String::new();
    let mut paragraph = Vec::new();
    let mut fence = None;
    for line in source.lines() {
        if let Some((marker, length)) = fence {
            let trimmed = line.trim_start_matches(' ');
            let run = trimmed.bytes().take_while(|&byte| byte == marker).count();
            if line.len() - trimmed.len() <= 3 && run >= length && trimmed[run..].trim().is_empty()
            {
                output.push_str("</code></pre>\n");
                fence = None;
            } else {
                escape(&mut output, line);
                output.push('\n');
            }
        } else if let Some(opening) = opening_fence(line) {
            flush_paragraph(&mut output, &mut paragraph);
            output.push_str("<pre><code>");
            fence = Some(opening);
        } else if line.trim().is_empty() {
            flush_paragraph(&mut output, &mut paragraph);
        } else {
            paragraph.push(line);
        }
    }
    if fence.is_some() {
        output.push_str("</code></pre>\n");
    }
    flush_paragraph(&mut output, &mut paragraph);
    output
}

fn opening_fence(line: &str) -> Option<(u8, usize)> {
    let trimmed = line.trim_start_matches(' ');
    let marker = *trimmed.as_bytes().first()?;
    if line.len() - trimmed.len() > 3 || !matches!(marker, b'`' | b'~') {
        return None;
    }
    let count = trimmed.bytes().take_while(|&byte| byte == marker).count();
    (count >= 3 && (marker != b'`' || !trimmed[count..].contains('`'))).then_some((marker, count))
}

fn flush_paragraph(output: &mut String, lines: &mut Vec<&str>) {
    if !lines.is_empty() {
        output.push_str("<p>");
        inline(output, lines.join("\n").trim());
        output.push_str("</p>\n");
        lines.clear();
    }
}

fn inline(output: &mut String, text: &str) {
    let mut end = 0;
    for (at, marker) in text.match_indices(['`', '@']) {
        if at < end {
            continue;
        }
        let tail = &text[at + 1..];
        if marker == "`" {
            if let Some(close) = tail.find(['`', '\n'])
                && close != 0
                && tail.as_bytes()[close] == b'`'
            {
                escape(output, &text[end..at]);
                output.push_str("<code>");
                escape(output, &tail[..close]);
                output.push_str("</code>");
                end = at + close + 2;
            }
        } else if at == 0 || !handle_byte(text.as_bytes()[at - 1]) {
            let length = tail.bytes().take_while(|&byte| handle_byte(byte)).count();
            if length != 0 {
                escape(output, &text[end..at]);
                let handle = &tail[..length];
                output.push_str("<a href=\"/u/");
                output.push_str(handle);
                output.push_str("\">@");
                output.push_str(handle);
                output.push_str("</a>");
                end = at + length + 1;
            }
        }
    }
    escape(output, &text[end..]);
}

fn handle_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn escape(output: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            _ => output.push(c),
        }
    }
}
