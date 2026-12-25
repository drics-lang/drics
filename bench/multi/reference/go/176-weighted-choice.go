package main

import (
	"errors"
	"fmt"
	"math/rand/v2"
)

func weighted_choice(items []string, weights []int) (string, error) {
	if len(items) != len(weights) {
		return "", errors.New("length mismatch")
	}
	if len(items) == 0 {
		return "", errors.New("no items")
	}
	total := 0
	for i, w := range weights {
		if w < 0 {
			return "", fmt.Errorf("negative weight at %d", i)
		}
		total += w
	}
	if total == 0 {
		return "", errors.New("zero total")
	}
	r := rand.IntN(total)
	for i, w := range weights {
		if r < w {
			return items[i], nil
		}
		r -= w
	}
	return "", errors.New("unreachable")
}
