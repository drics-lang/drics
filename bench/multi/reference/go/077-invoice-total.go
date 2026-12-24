package main

import "fmt"

type Line struct {
	sku        string
	qty        int
	unit_cents int
}

func invoice_total(lines []Line, coupon string) (int, error) {
	subtotal := 0
	for i, l := range lines {
		if l.qty < 1 {
			return 0, fmt.Errorf("line %d: bad quantity", i+1)
		}
		if l.unit_cents < 0 {
			return 0, fmt.Errorf("line %d: bad price", i+1)
		}
		t := l.qty * l.unit_cents
		if l.qty >= 10 {
			t = t * 9 / 10
		}
		subtotal += t
	}
	switch coupon {
	case "":
		return subtotal, nil
	case "SAVE5":
		if subtotal >= 5000 {
			return subtotal - 500, nil
		}
		return subtotal, nil
	case "HALF":
		return subtotal / 2, nil
	}
	return 0, fmt.Errorf("unknown coupon %s", coupon)
}
