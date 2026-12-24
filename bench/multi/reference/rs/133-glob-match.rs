#[derive(Debug, Clone, PartialEq)]
struct Span {
    lo: String,
    hi: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Lit(String),
    AnyOne,
    Star,
    Globstar,
    Class(bool, Vec<Span>),
}

fn compile_glob(pat: &str) -> Result<Vec<Tok>, String> {
    let cs: Vec<char> = pat.chars().collect();
    let n = cs.len();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < n {
        let c = cs[i];
        match c {
            '*' => {
                let mut j = i;
                while j < n && cs[j] == '*' {
                    j += 1;
                }
                toks.push(if j - i == 1 { Tok::Star } else { Tok::Globstar });
                i = j;
            }
            '?' => {
                toks.push(Tok::AnyOne);
                i += 1;
            }
            '\\' => {
                if i + 1 >= n {
                    return Err("trailing backslash".to_string());
                }
                toks.push(Tok::Lit(cs[i + 1].to_string()));
                i += 2;
            }
            '[' => {
                let start = i;
                let mut j = i + 1;
                let mut neg = false;
                if j < n && cs[j] == '!' {
                    neg = true;
                    j += 1;
                }
                let k = match (j..n).find(|&k| cs[k] == ']') {
                    Some(k) => k,
                    None => return Err(format!("unclosed class at {start}")),
                };
                if k == j {
                    return Err(format!("empty class at {start}"));
                }
                let mut spans = Vec::new();
                let mut m = j;
                while m < k {
                    if m + 2 < k && cs[m + 1] == '-' {
                        if cs[m] > cs[m + 2] {
                            return Err(format!("bad range at {m}"));
                        }
                        spans.push(Span { lo: cs[m].to_string(), hi: cs[m + 2].to_string() });
                        m += 3;
                    } else {
                        spans.push(Span { lo: cs[m].to_string(), hi: cs[m].to_string() });
                        m += 1;
                    }
                }
                toks.push(Tok::Class(neg, spans));
                i = k + 1;
            }
            _ => {
                toks.push(Tok::Lit(c.to_string()));
                i += 1;
            }
        }
    }
    Ok(toks)
}

fn one_char(t: &Tok, c: char) -> bool {
    match t {
        Tok::Lit(s) => s.chars().next() == Some(c) && s.chars().count() == 1,
        Tok::AnyOne => c != '/',
        Tok::Class(neg, spans) => {
            if c == '/' {
                return false;
            }
            let cs = c.to_string();
            let hit = spans.iter().any(|s| s.lo.as_str() <= cs.as_str() && cs.as_str() <= s.hi.as_str());
            hit != *neg
        }
        _ => false,
    }
}

fn match_tokens(toks: &[Tok], path: &str) -> bool {
    let cs: Vec<char> = path.chars().collect();
    let m = cs.len();
    let mut nxt = vec![false; m + 1];
    nxt[m] = true;
    for t in toks.iter().rev() {
        let mut cur = vec![false; m + 1];
        for j in (0..=m).rev() {
            cur[j] = match t {
                Tok::Globstar => nxt[j] || (j < m && cur[j + 1]),
                Tok::Star => nxt[j] || (j < m && cs[j] != '/' && cur[j + 1]),
                _ => j < m && nxt[j + 1] && one_char(t, cs[j]),
            };
        }
        nxt = cur;
    }
    nxt[0]
}

fn glob_filter(pat: &str, paths: &[String]) -> Result<Vec<String>, String> {
    let toks = compile_glob(pat)?;
    Ok(paths.iter().filter(|p| match_tokens(&toks, p)).cloned().collect())
}
