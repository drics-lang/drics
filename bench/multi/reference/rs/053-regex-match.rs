enum Atom {
    Any,
    Char(char),
    Class(bool, Vec<(char, char)>),
}

impl Atom {
    fn accepts(&self, c: char) -> bool {
        match self {
            Atom::Any => true,
            Atom::Char(x) => *x == c,
            Atom::Class(negated, ranges) => ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi) != *negated,
        }
    }
}

fn class_member(p: &[char], j: usize) -> Result<(char, usize), String> {
    if p[j] == '\\' {
        if j + 1 >= p.len() {
            return Err(format!("bad pattern: trailing \\ at {j}"));
        }
        return Ok((p[j + 1], j + 2));
    }
    Ok((p[j], j + 1))
}

fn parse(p: &[char]) -> Result<Vec<(Atom, char)>, String> {
    let mut atoms: Vec<(Atom, char)> = Vec::new();
    let mut i = 0;
    while i < p.len() {
        let c = p[i];
        if "*+?".contains(c) {
            match atoms.last_mut() {
                Some(last) if last.1 == '1' => last.1 = c,
                _ => return Err(format!("bad pattern: nothing to repeat at {i}")),
            }
            i += 1;
            continue;
        }
        match c {
            '.' => {
                atoms.push((Atom::Any, '1'));
                i += 1;
            }
            '\\' => {
                if i + 1 >= p.len() {
                    return Err(format!("bad pattern: trailing \\ at {i}"));
                }
                atoms.push((Atom::Char(p[i + 1]), '1'));
                i += 2;
            }
            '[' => {
                let mut j = i + 1;
                let negated = p.get(j) == Some(&'^');
                if negated {
                    j += 1;
                }
                let mut ranges = Vec::new();
                loop {
                    if j >= p.len() {
                        return Err(format!("bad pattern: unclosed [ at {i}"));
                    }
                    if p[j] == ']' {
                        break;
                    }
                    let start = j;
                    let (lo, next) = class_member(p, j)?;
                    j = next;
                    if j + 1 < p.len() && p[j] == '-' && p[j + 1] != ']' {
                        let (hi, next) = class_member(p, j + 1)?;
                        if hi < lo {
                            return Err(format!("bad pattern: bad range at {start}"));
                        }
                        ranges.push((lo, hi));
                        j = next;
                    } else {
                        ranges.push((lo, lo));
                    }
                }
                if ranges.is_empty() {
                    return Err(format!("bad pattern: empty class at {i}"));
                }
                atoms.push((Atom::Class(negated, ranges), '1'));
                i = j + 1;
            }
            _ => {
                atoms.push((Atom::Char(c), '1'));
                i += 1;
            }
        }
    }
    Ok(atoms)
}

fn matches(pattern: &str, text: &str) -> Result<bool, String> {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let atoms = parse(&p)?;
    let (n, m) = (atoms.len(), t.len());
    // ok[a][i]: atoms[a..] match t[i..] exactly.
    let mut ok = vec![vec![false; m + 1]; n + 1];
    ok[n][m] = true;
    for a in (0..n).rev() {
        let (atom, q) = &atoms[a];
        let one = |i: usize| i < m && atom.accepts(t[i]);
        // star[i]: atom* followed by atoms[a + 1..] matches t[i..].
        let mut star = vec![false; m + 2];
        for i in (0..=m).rev() {
            star[i] = ok[a + 1][i] || (one(i) && star[i + 1]);
        }
        for i in 0..=m {
            ok[a][i] = match q {
                '?' => ok[a + 1][i] || (one(i) && ok[a + 1][i + 1]),
                '*' => star[i],
                '+' => one(i) && star[i + 1],
                _ => one(i) && ok[a + 1][i + 1],
            };
        }
    }
    Ok(ok[0][0])
}
