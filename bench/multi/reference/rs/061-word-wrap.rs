fn word_wrap(text: &str, width: i64) -> Vec<String> {
    assert!(width >= 1);
    let w = width as usize;
    let mut pieces: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|s| !s.is_empty()) {
        let cs: Vec<char> = word.chars().collect();
        for chunk in cs.chunks(w) {
            pieces.push(chunk.iter().collect());
        }
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for p in pieces {
        if cur.is_empty() {
            cur = p;
        } else if cur.len() + 1 + p.len() <= w {
            cur.push(' ');
            cur.push_str(&p);
        } else {
            lines.push(std::mem::replace(&mut cur, p));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}
