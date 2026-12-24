package main

import "errors"

type Chain struct {
	cost  int
	order string
}

func chainCheck(dims []int) {
	if len(dims) < 2 || len(dims) > 27 {
		panic("precondition")
	}
	for _, d := range dims {
		if d < 1 {
			panic("precondition")
		}
	}
}

func chain_order(dims []int) Chain {
	chainCheck(dims)
	n := len(dims) - 1
	best := make([][]int, n)
	split := make([][]int, n)
	for i := range best {
		best[i] = make([]int, n)
		split[i] = make([]int, n)
	}
	for length := 2; length <= n; length++ {
		for i := 0; i+length-1 < n; i++ {
			j := i + length - 1
			b := -1
			for k := i; k < j; k++ {
				c := best[i][k] + best[k+1][j] + dims[i]*dims[k+1]*dims[j+1]
				if b < 0 || c < b {
					b = c
					split[i][j] = k
				}
			}
			best[i][j] = b
		}
	}
	var show func(i, j int) string
	show = func(i, j int) string {
		if i == j {
			return string(rune('A' + i))
		}
		k := split[i][j]
		return "(" + show(i, k) + show(k+1, j) + ")"
	}
	return Chain{best[0][n-1], show(0, n-1)}
}

func chain_cost(dims []int, order string) (int, error) {
	chainCheck(dims)
	n := len(dims) - 1
	bad := errors.New("bad order")
	pos, next := 0, 0
	var parse func() (int, int, int, error)
	parse = func() (int, int, int, error) {
		if pos >= len(order) {
			return 0, 0, 0, bad
		}
		ch := order[pos]
		if ch == '(' {
			pos++
			a0, a1, ac, err := parse()
			if err != nil {
				return 0, 0, 0, err
			}
			_, b1, bc, err := parse()
			if err != nil {
				return 0, 0, 0, err
			}
			if pos >= len(order) || order[pos] != ')' {
				return 0, 0, 0, bad
			}
			pos++
			return a0, b1, ac + bc + dims[a0]*dims[a1+1]*dims[b1+1], nil
		}
		if next < n && ch == byte('A'+next) {
			pos++
			next++
			return next - 1, next - 1, 0, nil
		}
		return 0, 0, 0, bad
	}
	_, _, c, err := parse()
	if err != nil {
		return 0, err
	}
	if pos != len(order) || next != n {
		return 0, bad
	}
	return c, nil
}
