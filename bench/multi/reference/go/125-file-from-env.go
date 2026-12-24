package main

import (
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
)

func sum_from_env(name string) (int, error) {
	path, ok := os.LookupEnv(name)
	if !ok {
		return 0, errors.New(name + " is not set")
	}
	if path == "" {
		return 0, errors.New(name + " is empty")
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return 0, errors.New("cannot read " + path)
	}
	total := 0
	for i, raw := range strings.Split(string(data), "\n") {
		line := strings.Trim(raw, " \t")
		if line == "" {
			continue
		}
		body := strings.TrimPrefix(line, "-")
		good := body != ""
		for _, c := range body {
			if c < '0' || c > '9' {
				good = false
			}
		}
		n, err := strconv.Atoi(line)
		if !good || err != nil {
			return 0, fmt.Errorf("line %d: not a number", i+1)
		}
		total += n
	}
	return total, nil
}
