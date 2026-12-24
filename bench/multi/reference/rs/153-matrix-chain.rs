#[derive(Debug, Clone, PartialEq)]
struct Chain {
    cost: i64,
    order: String,
}

fn check(dims: &[i64]) {
    assert!(dims.len() >= 2 && dims.len() <= 27 && dims.iter().all(|&d| d >= 1));
}

fn show(split: &[Vec<usize>], i: usize, j: usize, out: &mut String) {
    if i == j {
        out.push((b'A' + i as u8) as char);
        return;
    }
    let k = split[i][j];
    out.push('(');
    show(split, i, k, out);
    show(split, k + 1, j, out);
    out.push(')');
}

fn chain_order(dims: &[i64]) -> Chain {
    check(dims);
    let n = dims.len() - 1;
    let mut best = vec![vec![0i64; n]; n];
    let mut split = vec![vec![0usize; n]; n];
    for len in 2..=n {
        for i in 0..=n - len {
            let j = i + len - 1;
            let mut b = i64::MAX;
            for k in i..j {
                let c = best[i][k] + best[k + 1][j] + dims[i] * dims[k + 1] * dims[j + 1];
                if c < b {
                    b = c;
                    split[i][j] = k;
                }
            }
            best[i][j] = b;
        }
    }
    let mut order = String::new();
    show(&split, 0, n - 1, &mut order);
    Chain { cost: best[0][n - 1], order }
}

struct P<'a> {
    s: &'a [u8],
    pos: usize,
    next: usize,
    n: usize,
    dims: &'a [i64],
}

impl<'a> P<'a> {
    // Returns (first matrix, last matrix, cost).
    fn parse(&mut self) -> Result<(usize, usize, i64), String> {
        let bad = || "bad order".to_string();
        let ch = *self.s.get(self.pos).ok_or_else(bad)?;
        if ch == b'(' {
            self.pos += 1;
            let a = self.parse()?;
            let b = self.parse()?;
            if self.s.get(self.pos) != Some(&b')') {
                return Err(bad());
            }
            self.pos += 1;
            let d = self.dims;
            return Ok((a.0, b.1, a.2 + b.2 + d[a.0] * d[a.1 + 1] * d[b.1 + 1]));
        }
        if self.next < self.n && ch == b'A' + self.next as u8 {
            self.pos += 1;
            self.next += 1;
            return Ok((self.next - 1, self.next - 1, 0));
        }
        Err(bad())
    }
}

fn chain_cost(dims: &[i64], order: &str) -> Result<i64, String> {
    check(dims);
    let mut p = P { s: order.as_bytes(), pos: 0, next: 0, n: dims.len() - 1, dims };
    let r = p.parse()?;
    if p.pos != p.s.len() || p.next != p.n {
        return Err("bad order".to_string());
    }
    Ok(r.2)
}
