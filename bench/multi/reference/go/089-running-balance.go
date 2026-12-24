package main

import "fmt"

type Txn interface{ isTxn() }

type Deposit struct{ amount int }

type Withdraw struct{ amount int }

type Fee struct{}

func (Deposit) isTxn()  {}
func (Withdraw) isTxn() {}
func (Fee) isTxn()      {}

func running_balance(start int, txns []Txn) ([]int, error) {
	bal := start
	out := []int{}
	for i, t := range txns {
		n := i + 1
		var next int
		switch x := t.(type) {
		case Deposit:
			if x.amount <= 0 {
				return nil, fmt.Errorf("bad amount at txn %d", n)
			}
			next = bal + x.amount
		case Withdraw:
			if x.amount <= 0 {
				return nil, fmt.Errorf("bad amount at txn %d", n)
			}
			next = bal - x.amount
			if x.amount > 1000 {
				next -= 25
			}
		case Fee:
			next = bal - 25
		}
		if next < 0 {
			return nil, fmt.Errorf("overdraft at txn %d", n)
		}
		bal = next
		out = append(out, bal)
	}
	return out, nil
}
