// ---- one CSV record (RFC 4180, no line breaks inside fields) ----
fn csv_record(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    let mut at_start = true;
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' && at_start {
            quoted = true;
            at_start = false;
        } else if c == ',' {
            out.push(std::mem::take(&mut cur));
            at_start = true;
        } else {
            cur.push(c);
            at_start = false;
        }
    }
    out.push(cur);
    out
}

fn csv_quote(s: &str) -> String {
    if s.contains(',') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

use std::collections::HashMap;

fn units_ok(s: &str) -> bool {
    (1..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

fn price_cents(s: &str) -> Option<i64> {
    let (w, f) = match s.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (s, None),
    };
    if w.is_empty() || !w.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut cents = w.parse::<i64>().ok()? * 100;
    if let Some(f) = f {
        if f.is_empty() || f.len() > 2 || !f.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        cents += format!("{:0<2}", f).parse::<i64>().ok()?;
    }
    Some(cents)
}

fn money(c: i64) -> String {
    format!("{}.{:02}", c / 100, c % 100)
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_default();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {}", path, e);
            std::process::exit(1);
        }
    };
    let mut rows = Vec::new();
    for (n, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        rows.push((n + 1, csv_record(line)));
    }
    if rows.is_empty() {
        eprintln!("no header");
        std::process::exit(1);
    }
    let header = rows[0].1.clone();
    let col = |name: &str| header.iter().position(|h| h == name).unwrap_or_else(|| {
        eprintln!("no column {}", name);
        std::process::exit(1)
    });
    let (ri, pi, ui, ci) = (col("region"), col("product"), col("units"), col("price"));
    let mut agg: HashMap<String, (i64, i64, HashMap<String, i64>)> = HashMap::new();
    let (mut tu, mut tc) = (0i64, 0i64);
    for (n, f) in &rows[1..] {
        let cents = price_cents(&f.get(ci).cloned().unwrap_or_default());
        if f.len() != header.len() || !units_ok(&f[ui]) || cents.is_none() {
            eprintln!("line {}: bad row", n);
            continue;
        }
        let u: i64 = f[ui].parse().unwrap();
        let rev = u * cents.unwrap();
        let a = agg.entry(f[ri].clone()).or_insert((0, 0, HashMap::new()));
        a.0 += u;
        a.1 += rev;
        *a.2.entry(f[pi].clone()).or_insert(0) += rev;
        tu += u;
        tc += rev;
    }
    let mut regions: Vec<_> = agg.into_iter().collect();
    regions.sort_by(|a, b| b.1 .1.cmp(&a.1 .1).then(a.0.cmp(&b.0)));
    let mut out = String::from("region,units,revenue,top_product\n");
    for (region, (u, c, prods)) in regions {
        let mut ps: Vec<_> = prods.into_iter().collect();
        ps.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        out.push_str(&format!("{},{},{},{}\n", csv_quote(&region), u, money(c), csv_quote(&ps[0].0)));
    }
    out.push_str(&format!("TOTAL,{},{},\n", tu, money(tc)));
    print!("{}", out);
}
