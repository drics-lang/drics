#[derive(Debug, Clone, PartialEq)]
struct Txn {
    kind: String,
    amount: i64,
}

fn apply_ledger(balance: i64, txns: &[Txn]) -> Result<i64, String> {
    let mut balance = balance;
    for (i, t) in txns.iter().enumerate() {
        let n = i + 1;
        if t.kind != "deposit" && t.kind != "withdraw" {
            return Err(format!("txn {n}: unknown kind {}", t.kind));
        }
        if t.amount <= 0 {
            return Err(format!("txn {n}: bad amount"));
        }
        if t.kind == "deposit" {
            balance += t.amount;
        } else if t.amount > balance {
            return Err(format!("txn {n}: insufficient funds"));
        } else {
            balance -= t.amount;
        }
    }
    Ok(balance)
}
