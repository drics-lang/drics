use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct OrderLine {
    sku: String,
    qty: i64,
    price: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Order {
    id: String,
    customer: String,
    lines: Vec<OrderLine>,
    coupon: String,
}

fn validate_order(order: &Order, stock: &HashMap<String, i64>) -> Result<i64, String> {
    let ok_id = match order.id.strip_prefix("ORD-") {
        Some(d) => !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    };
    if !ok_id {
        return Err("bad id".to_string());
    }
    if order.customer.trim_matches(|c| c == ' ' || c == '\t').is_empty() {
        return Err("missing customer".to_string());
    }
    if order.lines.is_empty() {
        return Err("no lines".to_string());
    }
    let mut seen: Vec<&str> = Vec::new();
    let mut wanted: HashMap<&str, i64> = HashMap::new();
    for (i, line) in order.lines.iter().enumerate() {
        let n = i + 1;
        if line.qty < 1 {
            return Err(format!("line {}: bad quantity", n));
        }
        if line.price < 0 {
            return Err(format!("line {}: bad price", n));
        }
        if !stock.contains_key(&line.sku) {
            return Err(format!("line {}: unknown sku {}", n, line.sku));
        }
        if !wanted.contains_key(line.sku.as_str()) {
            seen.push(&line.sku);
        }
        *wanted.entry(&line.sku).or_insert(0) += line.qty;
    }
    for sku in seen {
        if wanted[sku] > stock[sku] {
            return Err(format!("not enough {}", sku));
        }
    }
    let subtotal: i64 = order.lines.iter().map(|l| l.qty * l.price).sum();
    match order.coupon.as_str() {
        "" => Ok(subtotal),
        "SAVE10" => Ok(subtotal * 90 / 100),
        "FLAT500" if subtotal >= 2000 => Ok(subtotal - 500),
        "FLAT500" => Err("coupon not applicable".to_string()),
        _ => Err("bad coupon".to_string()),
    }
}
