use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Sale {
    region: String,
    month: i64,
    amount: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct PivotRow {
    region: String,
    cells: Vec<i64>,
    total: i64,
}

fn pivot(sales: &[Sale], months: i64) -> Result<Vec<PivotRow>, String> {
    if months < 1 {
        return Err("no months".to_string());
    }
    for (i, s) in sales.iter().enumerate() {
        if s.month < 1 || s.month > months {
            return Err(format!("sale {}: bad month", i + 1));
        }
        if s.amount < 0 {
            return Err(format!("sale {}: negative amount", i + 1));
        }
    }
    let n = months as usize;
    let mut by: HashMap<&str, Vec<i64>> = HashMap::new();
    let mut all = vec![0i64; n];
    for s in sales {
        let m = (s.month - 1) as usize;
        by.entry(s.region.as_str()).or_insert_with(|| vec![0; n])[m] += s.amount;
        all[m] += s.amount;
    }
    let mut rows: Vec<PivotRow> = by
        .into_iter()
        .map(|(r, cells)| {
            let total = cells.iter().sum();
            PivotRow { region: r.to_string(), cells, total }
        })
        .collect();
    rows.sort_by(|x, y| y.total.cmp(&x.total).then_with(|| x.region.cmp(&y.region)));
    let total = all.iter().sum();
    rows.push(PivotRow { region: "*".to_string(), cells: all, total });
    Ok(rows)
}
