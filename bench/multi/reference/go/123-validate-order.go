package main

import (
	"errors"
	"fmt"
	"strings"
)

type OrderLine struct {
	sku   string
	qty   int
	price int
}

type Order struct {
	id       string
	customer string
	lines    []OrderLine
	coupon   string
}

func validate_order(order Order, stock map[string]int) (int, error) {
	digits, ok := strings.CutPrefix(order.id, "ORD-")
	ok = ok && digits != ""
	for _, c := range digits {
		if c < '0' || c > '9' {
			ok = false
		}
	}
	if !ok {
		return 0, errors.New("bad id")
	}
	if strings.Trim(order.customer, " \t") == "" {
		return 0, errors.New("missing customer")
	}
	if len(order.lines) == 0 {
		return 0, errors.New("no lines")
	}
	skus := []string{}
	wanted := map[string]int{}
	subtotal := 0
	for i, line := range order.lines {
		n := i + 1
		if line.qty < 1 {
			return 0, fmt.Errorf("line %d: bad quantity", n)
		}
		if line.price < 0 {
			return 0, fmt.Errorf("line %d: bad price", n)
		}
		if _, known := stock[line.sku]; !known {
			return 0, fmt.Errorf("line %d: unknown sku %s", n, line.sku)
		}
		if _, seen := wanted[line.sku]; !seen {
			skus = append(skus, line.sku)
		}
		wanted[line.sku] += line.qty
		subtotal += line.qty * line.price
	}
	for _, sku := range skus {
		if wanted[sku] > stock[sku] {
			return 0, errors.New("not enough " + sku)
		}
	}
	switch order.coupon {
	case "":
		return subtotal, nil
	case "SAVE10":
		return subtotal * 90 / 100, nil
	case "FLAT500":
		if subtotal < 2000 {
			return 0, errors.New("coupon not applicable")
		}
		return subtotal - 500, nil
	}
	return 0, errors.New("bad coupon")
}
