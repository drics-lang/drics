package main

import (
	"errors"
	"strconv"
	"strings"
)

func parse_duration(text string) (int, error) {
	if text == "" {
		return 0, errors.New("empty duration")
	}
	total, digits, last := 0, "", -1
	for _, c := range text {
		if c >= '0' && c <= '9' {
			digits += string(c)
		} else if k := strings.IndexRune("hms", c); k >= 0 {
			if digits == "" {
				return 0, errors.New("bad duration")
			}
			if k <= last {
				return 0, errors.New("unit out of order")
			}
			last = k
			v, _ := strconv.Atoi(digits)
			total += v * []int{3600, 60, 1}[k]
			digits = ""
		} else {
			return 0, errors.New("bad duration")
		}
	}
	if digits != "" {
		return 0, errors.New("missing unit")
	}
	return total, nil
}
