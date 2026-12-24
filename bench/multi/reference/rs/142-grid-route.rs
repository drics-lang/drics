use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug, Clone, PartialEq)]
struct Route {
    cost: i64,
    moves: String,
}

fn check(grid: &[String]) -> Result<Vec<Vec<char>>, String> {
    let g: Vec<Vec<char>> = grid.iter().map(|r| r.chars().collect()).collect();
    let w = g.first().map_or(0, |r| r.len());
    if g.iter().any(|r| r.len() != w) {
        return Err("ragged grid".to_string());
    }
    let (mut s, mut gl) = (0, 0);
    for (r, row) in g.iter().enumerate() {
        for (c, &ch) in row.iter().enumerate() {
            match ch {
                'S' => s += 1,
                'G' => gl += 1,
                '#' | '1'..='9' => {}
                _ => return Err(format!("bad cell at {},{}", r, c)),
            }
        }
    }
    if s != 1 {
        return Err("need one S".to_string());
    }
    if gl != 1 {
        return Err("need one G".to_string());
    }
    Ok(g)
}

fn cost(ch: char) -> i64 {
    if ch == 'S' || ch == 'G' { 1 } else { ch as i64 - '0' as i64 }
}

fn find(g: &[Vec<char>], want: char) -> (usize, usize) {
    for (r, row) in g.iter().enumerate() {
        for (c, &ch) in row.iter().enumerate() {
            if ch == want {
                return (r, c);
            }
        }
    }
    unreachable!()
}

fn neighbours(g: &[Vec<char>], r: usize, c: usize) -> Vec<(char, usize, usize)> {
    let (h, w) = (g.len() as i64, g[0].len() as i64);
    let mut out = Vec::new();
    for (m, dr, dc) in [('D', 1i64, 0i64), ('L', 0, -1), ('R', 0, 1), ('U', -1, 0)] {
        let (rr, cc) = (r as i64 + dr, c as i64 + dc);
        if rr >= 0 && rr < h && cc >= 0 && cc < w && g[rr as usize][cc as usize] != '#' {
            out.push((m, rr as usize, cc as usize));
        }
    }
    out
}

fn dists(g: &[Vec<char>]) -> Vec<Vec<i64>> {
    let mut d = vec![vec![-1i64; g[0].len()]; g.len()];
    let (gr, gc) = find(g, 'G');
    d[gr][gc] = 0;
    let mut pq = BinaryHeap::new();
    pq.push(Reverse((0i64, gr, gc)));
    while let Some(Reverse((dist, r, c))) = pq.pop() {
        if dist > d[r][c] {
            continue;
        }
        let nd = dist + cost(g[r][c]);
        for (_, rr, cc) in neighbours(g, r, c) {
            if d[rr][cc] == -1 || nd < d[rr][cc] {
                d[rr][cc] = nd;
                pq.push(Reverse((nd, rr, cc)));
            }
        }
    }
    d
}

fn route_costs(grid: &[String]) -> Result<Vec<Vec<i64>>, String> {
    let g = check(grid)?;
    Ok(dists(&g))
}

fn cheapest_route(grid: &[String]) -> Result<Route, String> {
    let g = check(grid)?;
    let d = dists(&g);
    let (mut r, mut c) = find(&g, 'S');
    if d[r][c] < 0 {
        return Err("no route".to_string());
    }
    let total = d[r][c];
    let mut moves = String::new();
    while g[r][c] != 'G' {
        for (m, rr, cc) in neighbours(&g, r, c) {
            if d[rr][cc] >= 0 && cost(g[rr][cc]) + d[rr][cc] == d[r][c] {
                moves.push(m);
                r = rr;
                c = cc;
                break;
            }
        }
    }
    Ok(Route { cost: total, moves })
}
