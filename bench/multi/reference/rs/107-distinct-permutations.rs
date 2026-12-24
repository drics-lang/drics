fn build(counts: &mut [usize; 26], prefix: &mut String, left: usize, out: &mut Vec<String>) {
    if left == 0 {
        out.push(prefix.clone());
        return;
    }
    for k in 0..26 {
        if counts[k] > 0 {
            counts[k] -= 1;
            prefix.push((b'a' + k as u8) as char);
            build(counts, prefix, left - 1, out);
            prefix.pop();
            counts[k] += 1;
        }
    }
}

fn distinct_permutations(letters: &str) -> Vec<String> {
    let mut counts = [0usize; 26];
    for b in letters.bytes() {
        counts[(b - b'a') as usize] += 1;
    }
    let mut out = Vec::new();
    build(&mut counts, &mut String::new(), letters.len(), &mut out);
    out
}
