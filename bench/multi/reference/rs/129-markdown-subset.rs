#[derive(Debug, Clone, PartialEq)]
enum Block {
    Heading(i64, String),
    Para(String),
    Bullets(Vec<String>),
    Code(Vec<String>),
}

fn heading_of(line: &str) -> Option<Block> {
    let k = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&k) && line.as_bytes().get(k) == Some(&b' ') {
        return Some(Block::Heading(k as i64, line[k + 1..].trim_matches(' ').to_string()));
    }
    None
}

fn parse_blocks(src: &str) -> Result<Vec<Block>, String> {
    let lines: Vec<&str> = src.split('\n').collect();
    let tab = lines.iter().position(|l| l.contains('\t')).map(|i| i + 1);
    let mut opened: Option<usize> = None;
    for (i, l) in lines.iter().enumerate() {
        if *l == "```" {
            opened = if opened.is_none() { Some(i + 1) } else { None };
        }
    }
    match (tab, opened) {
        (Some(t), Some(o)) if t > o => return Err(format!("line {}: unclosed code block", o)),
        (Some(t), _) => return Err(format!("line {}: tab character", t)),
        (None, Some(o)) => return Err(format!("line {}: unclosed code block", o)),
        _ => {}
    }
    let mut blocks = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut items: Vec<String> = Vec::new();
    let mut code: Option<Vec<String>> = None;
    fn flush(blocks: &mut Vec<Block>, para: &mut Vec<String>, items: &mut Vec<String>) {
        if !para.is_empty() {
            blocks.push(Block::Para(para.join(" ")));
            para.clear();
        }
        if !items.is_empty() {
            blocks.push(Block::Bullets(std::mem::take(items)));
        }
    }
    for line in lines {
        if let Some(c) = code.as_mut() {
            if line == "```" {
                blocks.push(Block::Code(code.take().unwrap()));
            } else {
                c.push(line.to_string());
            }
            continue;
        }
        if line == "```" {
            flush(&mut blocks, &mut para, &mut items);
            code = Some(Vec::new());
        } else if line.trim_matches(' ').is_empty() {
            flush(&mut blocks, &mut para, &mut items);
        } else if let Some(h) = heading_of(line) {
            flush(&mut blocks, &mut para, &mut items);
            blocks.push(h);
        } else if let Some(rest) = line.strip_prefix("- ") {
            if !para.is_empty() {
                flush(&mut blocks, &mut para, &mut items);
            }
            items.push(rest.trim_matches(' ').to_string());
        } else {
            if !items.is_empty() {
                flush(&mut blocks, &mut para, &mut items);
            }
            para.push(line.trim_matches(' ').to_string());
        }
    }
    flush(&mut blocks, &mut para, &mut items);
    Ok(blocks)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn render_inline(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'`' {
            match text[i + 1..].find('`').map(|k| k + i + 1) {
                Some(j) if j > i + 1 => {
                    out.push_str("<code>");
                    out.push_str(&escape(&text[i + 1..j]));
                    out.push_str("</code>");
                    i = j + 1;
                }
                _ => {
                    out.push('`');
                    i += 1;
                }
            }
        } else if text[i..].starts_with("**") {
            match text[i + 2..].find("**").map(|k| k + i + 2) {
                Some(j) if j > i + 2 => {
                    out.push_str("<strong>");
                    out.push_str(&render_inline(&text[i + 2..j]));
                    out.push_str("</strong>");
                    i = j + 2;
                }
                _ => {
                    out.push_str("**");
                    i += 2;
                }
            }
        } else if b[i] == b'_' {
            match text[i + 1..].find('_').map(|k| k + i + 1) {
                Some(j) if j > i + 1 => {
                    out.push_str("<em>");
                    out.push_str(&render_inline(&text[i + 1..j]));
                    out.push_str("</em>");
                    i = j + 1;
                }
                _ => {
                    out.push('_');
                    i += 1;
                }
            }
        } else {
            out.push_str(&escape(&text[i..i + 1]));
            i += 1;
        }
    }
    out
}

fn render_markdown(src: &str) -> Result<String, String> {
    let parts: Vec<String> = parse_blocks(src)?
        .iter()
        .map(|b| match b {
            Block::Heading(l, t) => format!("<h{}>{}</h{}>", l, render_inline(t), l),
            Block::Para(t) => format!("<p>{}</p>", render_inline(t)),
            Block::Bullets(items) => {
                let mut v = vec!["<ul>".to_string()];
                v.extend(items.iter().map(|t| format!("<li>{}</li>", render_inline(t))));
                v.push("</ul>".to_string());
                v.join("\n")
            }
            Block::Code(lines) => {
                let body: Vec<String> = lines.iter().map(|l| escape(l)).collect();
                format!("<pre><code>{}</code></pre>", body.join("\n"))
            }
        })
        .collect();
    Ok(parts.join("\n"))
}
