package main

import (
	"fmt"
	"math/big"
	"strings"
)

func isNumber(t string) bool {
	d := strings.TrimPrefix(t, "-")
	if d == "" {
		return false
	}
	for _, c := range d {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}

func rpn_big(src string) (string, error) {
	st := []*big.Int{}
	for i, t := range strings.Fields(src) {
		n := i + 1
		if isNumber(t) {
			v, _ := new(big.Int).SetString(t, 10)
			st = append(st, v)
			continue
		}
		if t != "+" && t != "-" && t != "*" {
			return "", fmt.Errorf("token %d: bad token: %s", n, t)
		}
		if len(st) < 2 {
			return "", fmt.Errorf("token %d: stack underflow", n)
		}
		a, b := st[len(st)-2], st[len(st)-1]
		st = st[:len(st)-2]
		r := new(big.Int)
		switch t {
		case "+":
			r.Add(a, b)
		case "-":
			r.Sub(a, b)
		case "*":
			r.Mul(a, b)
		}
		st = append(st, r)
	}
	if len(st) == 0 {
		return "", fmt.Errorf("empty expression")
	}
	if len(st) > 1 {
		return "", fmt.Errorf("leftover values: %d", len(st))
	}
	return st[0].String(), nil
}
