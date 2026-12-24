use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
struct Ladder {
    steps: i64,
    ways: i64,
}

fn one_letter_moves(word: &str, words: &[String]) -> Vec<String> {
    let a: Vec<char> = word.chars().collect();
    let mut out = BTreeSet::new();
    for w in words {
        let b: Vec<char> = w.chars().collect();
        if b.len() == a.len() && a.iter().zip(&b).filter(|(x, y)| x != y).count() == 1 {
            out.insert(w.clone());
        }
    }
    out.into_iter().collect()
}

fn ladder(start: &str, goal: &str, words: &[String]) -> Ladder {
    if start == goal {
        return Ladder { steps: 1, ways: 1 };
    }
    let pool: HashSet<&str> = words.iter().map(|s| s.as_str()).filter(|w| w.len() == start.len()).collect();
    if !pool.contains(goal) {
        return Ladder { steps: 0, ways: 0 };
    }
    let mut dist: HashMap<String, i64> = HashMap::new();
    let mut ways: HashMap<String, i64> = HashMap::new();
    dist.insert(start.to_string(), 1);
    ways.insert(start.to_string(), 1);
    let mut frontier = vec![start.to_string()];
    while !frontier.is_empty() && !dist.contains_key(goal) {
        let mut next = Vec::new();
        for u in &frontier {
            let du = dist[u];
            let wu = ways[u];
            let mut b: Vec<u8> = u.bytes().collect();
            for i in 0..b.len() {
                let orig = b[i];
                for ch in b'a'..=b'z' {
                    if ch == orig {
                        continue;
                    }
                    b[i] = ch;
                    let v = String::from_utf8(b.clone()).unwrap();
                    if pool.contains(v.as_str()) {
                        if !dist.contains_key(&v) {
                            dist.insert(v.clone(), du + 1);
                            ways.insert(v.clone(), 0);
                            next.push(v.clone());
                        }
                        if dist[&v] == du + 1 {
                            *ways.get_mut(&v).unwrap() += wu;
                        }
                    }
                }
                b[i] = orig;
            }
        }
        frontier = next;
    }
    match dist.get(goal) {
        Some(&d) => Ladder { steps: d, ways: ways[goal] },
        None => Ladder { steps: 0, ways: 0 },
    }
}
