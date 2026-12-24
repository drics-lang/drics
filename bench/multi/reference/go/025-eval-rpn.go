package main

import (
	"errors"
	"strconv"
	"strings"
)

func eval_rpn(expr string) (int, error) {
	toks := []string{}
	for _, t := range strings.Split(expr, " ") {
		if t != "" {
			toks = append(toks, t)
		}
	}
	if len(toks) == 0 {
		return 0, errors.New("empty expression")
	}
	st := []int{}
	for _, t := range toks {
		switch t {
		case "+", "-", "*", "/":
			if len(st) < 2 {
				return 0, errors.New("stack underflow")
			}
			a, b := st[len(st)-2], st[len(st)-1]
			st = st[:len(st)-2]
			var r int
			switch t {
			case "+":
				r = a + b
			case "-":
				r = a - b
			case "*":
				r = a * b
			case "/":
				if b == 0 {
					return 0, errors.New("division by zero")
				}
				r = a / b
			}
			st = append(st, r)
		default:
			d := t
			if d[0] == '+' || d[0] == '-' {
				d = d[1:]
			}
			ok := d != ""
			for _, c := range d {
				if c < '0' || c > '9' {
					ok = false
				}
			}
			v, err := strconv.Atoi(t)
			if !ok || err != nil {
				return 0, errors.New("invalid token: " + t)
			}
			st = append(st, v)
		}
	}
	if len(st) != 1 {
		return 0, errors.New("leftover values")
	}
	return st[0], nil
}
