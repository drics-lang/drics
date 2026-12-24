#[derive(Debug, Clone, PartialEq)]
struct Editor {
    text: String,
    cursor: i64,
    undo_depth: i64,
    redo_depth: i64,
}

fn count(s: &str) -> Option<usize> {
    if !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn run_editor(commands: &[String]) -> Result<Editor, String> {
    let mut text = String::new();
    let mut cur: usize = 0;
    let mut undo: Vec<(String, usize)> = Vec::new();
    let mut redo: Vec<(String, usize)> = Vec::new();
    let mut last_was_type = false;
    for (i, c) in commands.iter().enumerate() {
        let bad = || format!("command {}: bad command", i + 1);
        let mut is_type = false;
        if let Some(t) = c.strip_prefix("type ") {
            if t.is_empty() {
                return Err(bad());
            }
            if !last_was_type {
                undo.push((text.clone(), cur));
            }
            redo.clear();
            text.insert_str(cur, t);
            cur += t.len();
            is_type = true;
        } else if c == "home" {
            cur = 0;
        } else if c == "end" {
            cur = text.len();
        } else if c == "undo" {
            if let Some(s) = undo.pop() {
                redo.push((text.clone(), cur));
                (text, cur) = s;
            }
        } else if c == "redo" {
            if let Some(s) = redo.pop() {
                undo.push((text.clone(), cur));
                (text, cur) = s;
            }
        } else {
            let (word, arg) = c.split_once(' ').ok_or_else(bad)?;
            let n = count(arg).ok_or_else(bad)?;
            match word {
                "left" => cur = cur.saturating_sub(n),
                "right" => cur = (cur + n).min(text.len()),
                "backspace" => {
                    let a = cur.saturating_sub(n);
                    if a < cur {
                        undo.push((text.clone(), cur));
                        redo.clear();
                        text.replace_range(a..cur, "");
                        cur = a;
                    }
                }
                "delete" => {
                    let b = (cur + n).min(text.len());
                    if b > cur {
                        undo.push((text.clone(), cur));
                        redo.clear();
                        text.replace_range(cur..b, "");
                    }
                }
                _ => return Err(bad()),
            }
        }
        last_was_type = is_type;
    }
    Ok(Editor { text, cursor: cur as i64, undo_depth: undo.len() as i64, redo_depth: redo.len() as i64 })
}
