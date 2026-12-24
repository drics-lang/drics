fn max_by(words: &[String], key: impl Fn(String) -> i64) -> Option<String> {
    let mut best: Option<(String, i64)> = None;
    for w in words {
        let k = key(w.clone());
        match &best {
            Some((_, bk)) if k <= *bk => {}
            _ => best = Some((w.clone(), k)),
        }
    }
    best.map(|(w, _)| w)
}
