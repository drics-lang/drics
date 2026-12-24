from dataclasses import dataclass


@dataclass
class Account:
    owner: str
    balance: int


def withdraw(account: Account, amount: int) -> Account:  # raises ValueError on error
    if amount <= 0:
        raise ValueError("amount must be positive")
    if amount > account.balance:
        raise ValueError("insufficient funds")
    return Account(owner=account.owner, balance=account.balance - amount)
