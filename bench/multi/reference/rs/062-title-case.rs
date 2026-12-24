const SMALL: [&str; 15] = ["a", "an", "and", "as", "at", "but", "by", "for", "in", "nor", "of", "on", "or", "the", "to"];

fn title_case(text: &str) -> String {
    let parts: Vec<&str> = text.split(' ').collect();
    let first = parts.iter().position(|p| !p.is_empty());
    let last = parts.iter().rposition(|p| !p.is_empty());
    let mut out: Vec<String> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let w = p.to_ascii_lowercase();
        if w.is_empty() {
            out.push(w);
            continue;
        }
        let edge = Some(i) == first || Some(i) == last;
        let c = w.chars().next().unwrap();
        if (edge || !SMALL.contains(&w.as_str())) && c.is_ascii_lowercase() {
            out.push(c.to_ascii_uppercase().to_string() + &w[1..]);
        } else {
            out.push(w);
        }
    }
    out.join(" ")
}
