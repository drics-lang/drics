package main

import "errors"

type Account struct {
	owner   string
	balance int
}

func withdraw(account Account, amount int) (Account, error) {
	if amount <= 0 {
		return Account{}, errors.New("amount must be positive")
	}
	if amount > account.balance {
		return Account{}, errors.New("insufficient funds")
	}
	return Account{owner: account.owner, balance: account.balance - amount}, nil
}
