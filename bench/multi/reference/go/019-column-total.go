package main

import (
	"errors"
	"fmt"
	"strconv"
	"strings"
)

func isInt(s string) bool {
	d := s
	if len(d) > 0 && (d[0] == '+' || d[0] == '-') {
		d = d[1:]
	}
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

func column_total(csv string, column string) (int, error) {
	if strings.Trim(csv, " ") == "" {
		return 0, errors.New("empty input")
	}
	lines := strings.Split(csv, "\n")
	idx := -1
	for i, h := range strings.Split(lines[0], ",") {
		if strings.Trim(h, " ") == column {
			idx = i
			break
		}
	}
	if idx < 0 {
		return 0, errors.New("no column " + column)
	}
	total, row := 0, 0
	for _, line := range lines[1:] {
		if strings.Trim(line, " ") == "" {
			continue
		}
		row++
		cells := strings.Split(line, ",")
		if idx >= len(cells) {
			return 0, fmt.Errorf("row %d: missing value", row)
		}
		c := strings.Trim(cells[idx], " ")
		if !isInt(c) {
			return 0, fmt.Errorf("row %d: not a number", row)
		}
		v, _ := strconv.Atoi(c)
		total += v
	}
	return total, nil
}
