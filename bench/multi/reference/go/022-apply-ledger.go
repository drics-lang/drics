package main

import "fmt"

type Txn struct {
	kind   string
	amount int
}

func apply_ledger(balance int, txns []Txn) (int, error) {
	for i, t := range txns {
		n := i + 1
		if t.kind != "deposit" && t.kind != "withdraw" {
			return 0, fmt.Errorf("txn %d: unknown kind %s", n, t.kind)
		}
		if t.amount <= 0 {
			return 0, fmt.Errorf("txn %d: bad amount", n)
		}
		if t.kind == "withdraw" {
			if t.amount > balance {
				return 0, fmt.Errorf("txn %d: insufficient funds", n)
			}
			balance -= t.amount
		} else {
			balance += t.amount
		}
	}
	return balance, nil
}
