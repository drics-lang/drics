#[derive(Debug, Clone, PartialEq)]
enum Txn {
    Deposit(i64),
    Withdraw(i64),
    Fee,
}

fn running_balance(start: i64, txns: &[Txn]) -> Result<Vec<i64>, String> {
    let mut bal = start;
    let mut out = Vec::with_capacity(txns.len());
    for (i, t) in txns.iter().enumerate() {
        let n = i + 1;
        let next = match t {
            Txn::Deposit(a) | Txn::Withdraw(a) if *a <= 0 => {
                return Err(format!("bad amount at txn {}", n));
            }
            Txn::Deposit(a) => bal + a,
            Txn::Withdraw(a) => bal - a - if *a > 1000 { 25 } else { 0 },
            Txn::Fee => bal - 25,
        };
        if next < 0 {
            return Err(format!("overdraft at txn {}", n));
        }
        bal = next;
        out.push(bal);
    }
    Ok(out)
}
