fn main() {
    let mut total: usize = 0;
    for _ in 0..20 {
        let mut parts: Vec<String> = Vec::new();
        let mut i = 0;
        while i < 20_000 {
            parts.push(format!("w{}x", i % 97));
            i += 1;
        }
        let text = parts.join(",");
        let words: Vec<&str> = text.split(',').collect();
        for w in &words {
            total += w.chars().count();
        }
        total += text.chars().count();
    }
    println!("{total}");
}
