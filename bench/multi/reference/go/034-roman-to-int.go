package main

import "errors"

func roman_to_int(s string) (int, error) {
	if s == "" {
		return 0, errors.New("empty numeral")
	}
	val := map[rune]int{'I': 1, 'V': 5, 'X': 10, 'L': 50, 'C': 100, 'D': 500, 'M': 1000}
	vs := []int{}
	for _, c := range s {
		v, ok := val[c]
		if !ok {
			return 0, errors.New("invalid character: " + string(c))
		}
		vs = append(vs, v)
	}
	total := 0
	for i, v := range vs {
		if i+1 < len(vs) && v < vs[i+1] {
			total -= v
		} else {
			total += v
		}
	}
	return total, nil
}
