package main

import (
	"errors"
	"strconv"
	"strings"
)

func parse_numbers(text string) ([]int, error) {
	if strings.Trim(text, " ") == "" {
		return []int{}, nil
	}
	out := []int{}
	for _, item := range strings.Split(text, ",") {
		item = strings.Trim(item, " ")
		ok := len(item) > 0
		digits := item
		if ok && (item[0] == '+' || item[0] == '-') {
			digits = item[1:]
		}
		if digits == "" {
			ok = false
		}
		for _, c := range digits {
			if c < '0' || c > '9' {
				ok = false
			}
		}
		var v int64
		var err error
		if ok {
			v, err = strconv.ParseInt(item, 10, 64)
			ok = err == nil
		}
		if !ok {
			return nil, errors.New("invalid number: " + item)
		}
		out = append(out, int(v))
	}
	return out, nil
}
