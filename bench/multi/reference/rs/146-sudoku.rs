fn candidates(rows: &[String], r: i64, c: i64) -> String {
    assert!(rows.len() == 9 && rows.iter().all(|x| x.len() == 9 && x.chars().all(|ch| ch == '.' || ('1'..='9').contains(&ch))));
    assert!((0..9).contains(&r) && (0..9).contains(&c));
    let g: Vec<Vec<u8>> = rows.iter().map(|x| x.bytes().collect()).collect();
    let (r, c) = (r as usize, c as usize);
    if g[r][c] != b'.' {
        return String::new();
    }
    let mut used = [false; 256];
    for k in 0..9 {
        used[g[r][k] as usize] = true;
        used[g[k][c] as usize] = true;
    }
    let (br, bc) = (r / 3 * 3, c / 3 * 3);
    for i in 0..3 {
        for j in 0..3 {
            used[g[br + i][bc + j] as usize] = true;
        }
    }
    (b'1'..=b'9').filter(|&d| !used[d as usize]).map(|d| d as char).collect()
}

fn solve_sudoku(rows: &[String]) -> Result<Vec<String>, String> {
    if rows.len() != 9 || rows.iter().any(|x| x.chars().count() != 9) {
        return Err("bad shape".to_string());
    }
    if rows.iter().any(|x| x.chars().any(|ch| !(ch == '.' || ('1'..='9').contains(&ch)))) {
        return Err("bad character".to_string());
    }
    let mut g = [[0usize; 9]; 9];
    let mut row = [[false; 10]; 9];
    let mut col = [[false; 10]; 9];
    let mut bx = [[false; 10]; 9];
    let mut empty = Vec::new();
    for (r, x) in rows.iter().enumerate() {
        for (c, ch) in x.bytes().enumerate() {
            if ch == b'.' {
                empty.push((r, c));
                continue;
            }
            let d = (ch - b'0') as usize;
            let b = r / 3 * 3 + c / 3;
            if row[r][d] || col[c][d] || bx[b][d] {
                return Err("invalid puzzle".to_string());
            }
            row[r][d] = true;
            col[c][d] = true;
            bx[b][d] = true;
            g[r][c] = d;
        }
    }
    let mut k: i64 = 0;
    while k >= 0 && (k as usize) < empty.len() {
        let (r, c) = empty[k as usize];
        let b = r / 3 * 3 + c / 3;
        let mut d = g[r][c];
        if d > 0 {
            row[r][d] = false;
            col[c][d] = false;
            bx[b][d] = false;
        }
        d += 1;
        while d <= 9 && (row[r][d] || col[c][d] || bx[b][d]) {
            d += 1;
        }
        if d <= 9 {
            g[r][c] = d;
            row[r][d] = true;
            col[c][d] = true;
            bx[b][d] = true;
            k += 1;
        } else {
            g[r][c] = 0;
            k -= 1;
        }
    }
    if k < 0 {
        return Err("no solution".to_string());
    }
    Ok(g.iter().map(|r| r.iter().map(|d| char::from(b'0' + *d as u8)).collect()).collect())
}
