#[derive(Debug, Clone, PartialEq)]
struct Account {
    owner: String,
    balance: i64,
}

fn withdraw(account: &Account, amount: i64) -> Result<Account, String> {
    if amount <= 0 {
        return Err("amount must be positive".to_string());
    }
    if amount > account.balance {
        return Err("insufficient funds".to_string());
    }
    Ok(Account {
        owner: account.owner.clone(),
        balance: account.balance - amount,
    })
}
