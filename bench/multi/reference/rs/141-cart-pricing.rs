use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
struct Product {
    sku: String,
    price: i64,
    category: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Coupon {
    code: String,
    deal: Deal,
}

#[derive(Debug, Clone, PartialEq)]
struct Receipt {
    lines: Vec<String>,
    subtotal: i64,
    discount: i64,
    tax: i64,
    total: i64,
}

#[derive(Debug, Clone, PartialEq)]
enum Deal {
    PercentOff(i64, String),
    AmountOff(i64, i64),
}

fn format_cents(c: i64) -> String {
    let sign = if c < 0 { "-" } else { "" };
    let a = c.abs();
    format!("{}{}.{:02}", sign, a / 100, a % 100)
}

fn read_order(catalog: &[Product], cart: &[String]) -> Result<(Vec<String>, HashMap<String, i64>), String> {
    let known: HashSet<&str> = catalog.iter().map(|p| p.sku.as_str()).collect();
    let mut order = Vec::new();
    let mut qty: HashMap<String, i64> = HashMap::new();
    for (i, line) in cart.iter().enumerate() {
        let n = i + 1;
        let w: Vec<&str> = line.split(' ').filter(|x| !x.is_empty()).collect();
        let ok = w.len() == 2
            && !w[1].is_empty()
            && w[1].len() <= 4
            && w[1].bytes().all(|c| c.is_ascii_digit());
        if !ok {
            return Err(format!("line {}: bad line", n));
        }
        let k: i64 = w[1].parse().unwrap();
        if k == 0 {
            return Err(format!("line {}: bad line", n));
        }
        if !known.contains(w[0]) {
            return Err(format!("line {}: unknown sku {}", n, w[0]));
        }
        if !qty.contains_key(w[0]) {
            order.push(w[0].to_string());
        }
        *qty.entry(w[0].to_string()).or_insert(0) += k;
    }
    Ok((order, qty))
}

fn parse_cart(catalog: &[Product], cart: &[String]) -> Result<HashMap<String, i64>, String> {
    Ok(read_order(catalog, cart)?.1)
}

fn price_cart(
    catalog: &[Product],
    cart: &[String],
    coupons: &[Coupon],
    codes: &[String],
    rates: &HashMap<String, i64>,
) -> Result<Receipt, String> {
    let (order, qty) = read_order(catalog, cart)?;
    let products: HashMap<&str, &Product> = catalog.iter().map(|p| (p.sku.as_str(), p)).collect();
    let subtotal: i64 = order.iter().map(|s| products[s.as_str()].price * qty[s]).sum();
    let mut book: HashMap<&str, &Deal> = HashMap::new();
    for c in coupons {
        book.entry(c.code.as_str()).or_insert(&c.deal);
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut percents: Vec<(i64, &str)> = Vec::new();
    let mut fixed = 0;
    for code in codes {
        let deal = *book.get(code.as_str()).ok_or_else(|| format!("unknown coupon {}", code))?;
        if !seen.insert(code.as_str()) {
            return Err(format!("duplicate coupon {}", code));
        }
        match deal {
            Deal::PercentOff(p, cat) => percents.push((*p, cat.as_str())),
            Deal::AmountOff(amount, need) => {
                if subtotal < *need {
                    return Err(format!("coupon {} needs a subtotal of {}", code, format_cents(*need)));
                }
                fixed += amount;
            }
        }
    }
    let mut lines = Vec::new();
    let mut line_disc = 0;
    let mut tax = 0;
    for sku in &order {
        let p = products[sku.as_str()];
        let q = qty[sku];
        let amount = p.price * q;
        let pct = percents
            .iter()
            .filter(|(_, c)| c.is_empty() || *c == p.category)
            .map(|(x, _)| *x)
            .max()
            .unwrap_or(0);
        let disc = amount * pct / 100;
        line_disc += disc;
        tax += ((amount - disc) * rates.get(&p.category).copied().unwrap_or(0) + 5000) / 10000;
        let mut text = format!("{} x{} {}", sku, q, format_cents(amount));
        if disc > 0 {
            text.push_str(&format!(" (-{})", format_cents(disc)));
        }
        lines.push(text);
    }
    let capped = fixed.min(subtotal - line_disc);
    let discount = line_disc + capped;
    Ok(Receipt { lines, subtotal, discount, tax, total: subtotal - discount + tax })
}
