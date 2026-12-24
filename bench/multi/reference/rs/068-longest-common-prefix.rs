fn common_prefix(words: &[String]) -> Option<String> {
    let (first, rest) = words.split_first()?;
    let mut prefix: Vec<char> = first.chars().collect();
    for w in rest {
        let k = prefix.iter().zip(w.chars()).take_while(|(a, b)| **a == *b).count();
        prefix.truncate(k);
    }
    Some(prefix.into_iter().collect())
}
