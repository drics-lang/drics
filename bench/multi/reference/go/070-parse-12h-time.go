package main

import (
	"strconv"
	"strings"
)

func digitsOnly(s string) bool {
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return false
		}
	}
	return true
}

func parse_time12(text string) *int {
	head, rest, ok := strings.Cut(text, ":")
	if !ok || len(head) < 1 || len(head) > 2 || !digitsOnly(head) {
		return nil
	}
	hour, _ := strconv.Atoi(head)
	if hour < 1 || hour > 12 || len(rest) != 5 || rest[2] != ' ' || !digitsOnly(rest[:2]) {
		return nil
	}
	minutes, _ := strconv.Atoi(rest[:2])
	if minutes > 59 {
		return nil
	}
	base := 0
	switch strings.ToUpper(rest[3:]) {
	case "AM":
	case "PM":
		base = 12
	default:
		return nil
	}
	v := (hour%12+base)*60 + minutes
	return &v
}
