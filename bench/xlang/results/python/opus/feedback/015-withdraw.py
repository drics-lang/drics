from dataclasses import dataclass


@dataclass
class Account:
    owner: str
    balance: int


def withdraw(account: Account, amount: int) -> Account:
    """Return a new Account with amount withdrawn; raise ValueError on error."""
    if amount <= 0:
        raise ValueError("amount must be positive")
    if amount > account.balance:
        raise ValueError("insufficient funds")
    return Account(owner=account.owner, balance=account.balance - amount)


if __name__ == "__main__":
    original = Account(owner="ann", balance=100)
    assert withdraw(original, 30) == Account(owner="ann", balance=70)
    assert withdraw(original, 100) == Account(owner="ann", balance=0)
    assert original == Account(owner="ann", balance=100)

    for acc, amt, msg in [
        (Account("bob", 10), 11, "insufficient funds"),
        (Account("bob", 10), 0, "amount must be positive"),
        (Account("bob", -5), -1, "amount must be positive"),
    ]:
        try:
            withdraw(acc, amt)
        except ValueError as exc:
            assert str(exc) == msg
        else:
            raise AssertionError("expected ValueError")
    print("all tests passed")
