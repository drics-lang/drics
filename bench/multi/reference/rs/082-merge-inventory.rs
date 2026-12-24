use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
struct Stock {
    sku: String,
    qty: i64,
}

fn merge_inventory(a: &[Stock], b: &[Stock]) -> Result<Vec<Stock>, String> {
    let mut totals: BTreeMap<&str, i64> = BTreeMap::new();
    for s in a.iter().chain(b.iter()) {
        *totals.entry(s.sku.as_str()).or_insert(0) += s.qty;
    }
    if let Some((sku, _)) = totals.iter().find(|(_, q)| **q < 0) {
        return Err(format!("negative stock for {}", sku));
    }
    Ok(totals
        .into_iter()
        .filter(|(_, q)| *q != 0)
        .map(|(sku, qty)| Stock { sku: sku.to_string(), qty })
        .collect())
}
