use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Sale {
    region: String,
    product: String,
    units: i64,
    price: i64,
}

fn group_totals(sales: &[Sale], key: impl Fn(Sale) -> String, amount: impl Fn(Sale) -> i64) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    for s in sales {
        *out.entry(key(s.clone())).or_insert(0) += amount(s.clone());
    }
    out
}

fn ranked(totals: &HashMap<String, i64>) -> Vec<(String, i64)> {
    let mut v: Vec<(String, i64)> = totals.iter().map(|(k, t)| (k.clone(), *t)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

fn top_n(totals: &HashMap<String, i64>, n: i64) -> Vec<String> {
    assert!(n >= 0);
    ranked(totals).into_iter().take(n as usize).map(|(k, t)| format!("{}={}", k, t)).collect()
}

fn sales_report(sales: &[Sale], key: impl Fn(Sale) -> String, amount: impl Fn(Sale) -> i64, n: i64) -> Vec<String> {
    assert!(n >= 0);
    let totals = group_totals(sales, key, amount);
    let mut out = top_n(&totals, n);
    let rest: Vec<(String, i64)> = ranked(&totals).into_iter().skip(n as usize).collect();
    if !rest.is_empty() {
        out.push(format!("others={} groups={}", rest.iter().map(|r| r.1).sum::<i64>(), rest.len()));
    }
    out.push(format!("total={}", totals.values().sum::<i64>()));
    out
}
