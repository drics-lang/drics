package main

import "fmt"

type VmEvent struct {
	kind   string
	amount int
}

type Vending struct {
	state    VmState
	credit   int
	stock    int
	returned int
}

type VmState int

const (
	Idle VmState = iota
	Collecting
	SoldOut
)

func run_vending(price int, stock int, events []VmEvent) (Vending, error) {
	m := Vending{state: Idle, stock: stock}
	if stock == 0 {
		m.state = SoldOut
	}
	for n, e := range events {
		switch e.kind {
		case "coin":
			if e.amount != 5 && e.amount != 10 && e.amount != 25 {
				return Vending{}, fmt.Errorf("bad coin at %d", n)
			}
			if m.state == SoldOut {
				m.returned += e.amount
			} else {
				m.credit += e.amount
				m.state = Collecting
			}
		case "buy":
			if m.state == Collecting && m.credit >= price {
				m.stock--
				m.returned += m.credit - price
				m.credit = 0
				if m.stock == 0 {
					m.state = SoldOut
				} else {
					m.state = Idle
				}
			}
		case "refund":
			m.returned += m.credit
			m.credit = 0
			if m.state == Collecting {
				m.state = Idle
			}
		case "restock":
			if e.amount < 1 {
				return Vending{}, fmt.Errorf("bad restock at %d", n)
			}
			m.stock += e.amount
			if m.state == SoldOut {
				m.state = Idle
			}
		default:
			return Vending{}, fmt.Errorf("unknown event at %d", n)
		}
	}
	return m, nil
}
