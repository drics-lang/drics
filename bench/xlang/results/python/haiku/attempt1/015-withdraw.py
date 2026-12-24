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


if __name__ == "__main__":
    assert withdraw(Account(owner='ann', balance=100), 30) == Account(owner='ann', balance=70)
    assert withdraw(Account(owner='ann', balance=100), 100) == Account(owner='ann', balance=0)
    try:
        withdraw(Account(owner='bob', balance=10), 11)
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == "insufficient funds"
    try:
        withdraw(Account(owner='bob', balance=10), 0)
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == "amount must be positive"
    print("all tests passed")
