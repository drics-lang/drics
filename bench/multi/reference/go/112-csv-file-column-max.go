package main

import (
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
)

func isInt(s string) bool {
	body := strings.TrimPrefix(s, "-")
	if body == "" {
		return false
	}
	for _, c := range body {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}

func trimFields(line string) []string {
	parts := strings.Split(line, ",")
	for i := range parts {
		parts[i] = strings.Trim(parts[i], " ")
	}
	return parts
}

func column_max(path string, column string) (int, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return 0, errors.New("cannot read " + path)
	}
	text := string(data)
	if text == "" {
		return 0, errors.New("empty file")
	}
	lines := strings.Split(text, "\n")
	if strings.HasSuffix(text, "\n") {
		lines = lines[:len(lines)-1]
	}
	header := trimFields(lines[0])
	col := -1
	for i, h := range header {
		if h == column {
			col = i
			break
		}
	}
	if col < 0 {
		return 0, errors.New("no column " + column)
	}
	found := false
	best := 0
	for i := 1; i < len(lines); i++ {
		if strings.Trim(lines[i], " ") == "" {
			continue
		}
		fields := trimFields(lines[i])
		if len(fields) != len(header) {
			return 0, fmt.Errorf("line %d: wrong field count", i+1)
		}
		if !isInt(fields[col]) {
			return 0, fmt.Errorf("line %d: bad number", i+1)
		}
		v, err := strconv.Atoi(fields[col])
		if err != nil {
			return 0, fmt.Errorf("line %d: bad number", i+1)
		}
		if !found || v > best {
			best, found = v, true
		}
	}
	if !found {
		return 0, errors.New("no rows")
	}
	return best, nil
}
