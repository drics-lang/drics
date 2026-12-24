from dataclasses import dataclass


@dataclass
class Account:
    owner: str
    balance: int


def withdraw(account: Account, amount: int) -> Account:
    if amount <= 0:
        raise ValueError("amount must be positive")
    if amount > account.balance:
        raise ValueError("insufficient funds")
    return Account(account.owner, account.balance - amount)
