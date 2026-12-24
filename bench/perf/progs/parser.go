package main

import (
	"errors"
	"fmt"
	"strings"
)

func parseField(s string) (int64, error) {
	var n int64
	if s == "" {
		return 0, errors.New("empty")
	}
	for _, c := range s {
		if c < '0' || c > '9' {
			return 0, fmt.Errorf("bad digit %c", c)
		}
		n = n*10 + int64(c-48)
	}
	return n, nil
}

func parseLine(line string) (int64, error) {
	var total int64
	for f := range strings.SplitSeq(line, " ") {
		n, err := parseField(f)
		if err != nil {
			return 0, err
		}
		total += n
	}
	return total, nil
}

func main() {
	var lines []string
	for i := int64(0); i < 1000; i++ {
		if i%10 == 0 {
			lines = append(lines, fmt.Sprintf("%d 12 x%d", i, i))
		} else {
			lines = append(lines, fmt.Sprintf("%d 345 6789 %d", i, i*7))
		}
	}
	var good, bad, total int64
	for range 100 {
		for _, line := range lines {
			if n, err := parseLine(line); err == nil {
				good++
				total += n
			} else {
				bad++
			}
		}
	}
	fmt.Println(good, bad, total)
}
