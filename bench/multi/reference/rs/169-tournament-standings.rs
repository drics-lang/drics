use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Row {
    team: String,
    played: i64,
    won: i64,
    drawn: i64,
    lost: i64,
    scored: i64,
    conceded: i64,
    points: i64,
}

fn score(w: &str) -> Option<(i64, i64)> {
    let (a, b) = w.split_once('-')?;
    let ok = |s: &str| !s.is_empty() && s.len() <= 2 && s.bytes().all(|c| c.is_ascii_digit());
    if ok(a) && ok(b) {
        Some((a.parse().unwrap(), b.parse().unwrap()))
    } else {
        None
    }
}

fn points(f: i64, a: i64) -> i64 {
    if f > a {
        3
    } else if f == a {
        1
    } else {
        0
    }
}

fn standings(results: &str) -> Result<Vec<Row>, String> {
    let mut rows: HashMap<String, Row> = HashMap::new();
    let mut matches: Vec<(String, String, i64, i64)> = Vec::new();
    for (i, line) in results.split('\n').enumerate() {
        let n = i + 1;
        if line.chars().all(|c| c == ' ') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let idx: Vec<usize> = (0..words.len()).filter(|&j| score(words[j]).is_some()).collect();
        if idx.len() != 1 || idx[0] == 0 || idx[0] == words.len() - 1 {
            return Err(format!("line {}: bad result", n));
        }
        let k = idx[0];
        let home = words[..k].join(" ");
        let away = words[k + 1..].join(" ");
        let (g1, g2) = score(words[k]).unwrap();
        if home == away {
            return Err(format!("line {}: team plays itself", n));
        }
        for (t, f, a) in [(&home, g1, g2), (&away, g2, g1)] {
            let r = rows.entry(t.clone()).or_insert(Row {
                team: t.clone(), played: 0, won: 0, drawn: 0, lost: 0, scored: 0, conceded: 0, points: 0,
            });
            r.played += 1;
            r.scored += f;
            r.conceded += a;
            r.points += points(f, a);
            match points(f, a) {
                3 => r.won += 1,
                1 => r.drawn += 1,
                _ => r.lost += 1,
            }
        }
        matches.push((home, away, g1, g2));
    }
    let key = |r: &Row| (r.points, r.scored - r.conceded, r.scored);
    let mut h2h: HashMap<String, i64> = HashMap::new();
    for (h, a, g1, g2) in &matches {
        if key(&rows[h]) == key(&rows[a]) {
            *h2h.entry(h.clone()).or_insert(0) += points(*g1, *g2);
            *h2h.entry(a.clone()).or_insert(0) += points(*g2, *g1);
        }
    }
    let mut out: Vec<Row> = rows.into_values().collect();
    out.sort_by(|x, y| {
        key(y)
            .cmp(&key(x))
            .then_with(|| h2h.get(&y.team).unwrap_or(&0).cmp(h2h.get(&x.team).unwrap_or(&0)))
            .then_with(|| x.team.cmp(&y.team))
    });
    Ok(out)
}
