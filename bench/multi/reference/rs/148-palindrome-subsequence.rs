fn table(s: &[u8]) -> Vec<Vec<i64>> {
    let n = s.len();
    let mut dp = vec![vec![0i64; n + 1]; n + 1];
    for i in (0..n).rev() {
        dp[i][i + 1] = 1;
        for j in i + 2..=n {
            dp[i][j] = if s[i] == s[j - 1] { dp[i + 1][j - 1] + 2 } else { dp[i + 1][j].max(dp[i][j - 1]) };
        }
    }
    dp
}

fn palindrome_length(s: &str) -> i64 {
    if s.is_empty() {
        return 0;
    }
    table(s.as_bytes())[0][s.len()]
}

fn best_palindrome(s: &str) -> String {
    let b = s.as_bytes();
    if b.is_empty() {
        return String::new();
    }
    let dp = table(b);
    let (mut i, mut j) = (0usize, b.len());
    let mut left = Vec::new();
    let mut mid = None;
    while i < j {
        let need = dp[i][j];
        for ch in b'a'..=b'z' {
            let p = match (i..j).find(|&k| b[k] == ch) {
                Some(p) => p,
                None => continue,
            };
            let q = (i..j).rev().find(|&k| b[k] == ch).unwrap();
            if p < q && dp[p + 1][q] + 2 == need {
                left.push(ch);
                i = p + 1;
                j = q;
                break;
            }
            if need == 1 {
                mid = Some(ch);
                i = j;
                break;
            }
        }
    }
    let mut out = left.clone();
    if let Some(m) = mid {
        out.push(m);
    }
    out.extend(left.iter().rev());
    String::from_utf8(out).unwrap()
}
