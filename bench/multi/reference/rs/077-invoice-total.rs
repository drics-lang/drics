#[derive(Debug, Clone, PartialEq)]
struct Line {
    sku: String,
    qty: i64,
    unit_cents: i64,
}

fn invoice_total(lines: &[Line], coupon: &str) -> Result<i64, String> {
    let mut subtotal = 0i64;
    for (i, l) in lines.iter().enumerate() {
        if l.qty < 1 {
            return Err(format!("line {}: bad quantity", i + 1));
        }
        if l.unit_cents < 0 {
            return Err(format!("line {}: bad price", i + 1));
        }
        let mut t = l.qty * l.unit_cents;
        if l.qty >= 10 {
            t = t * 9 / 10;
        }
        subtotal += t;
    }
    match coupon {
        "" => Ok(subtotal),
        "SAVE5" => Ok(if subtotal >= 5000 { subtotal - 500 } else { subtotal }),
        "HALF" => Ok(subtotal / 2),
        _ => Err(format!("unknown coupon {}", coupon)),
    }
}
