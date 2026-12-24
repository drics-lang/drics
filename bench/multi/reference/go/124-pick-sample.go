package main

import (
	"errors"
	"math/rand/v2"
	"sort"
)

func pick_sample(items []int, k int) ([]int, error) {
	if k < 0 {
		return nil, errors.New("bad k")
	}
	if k > len(items) {
		return nil, errors.New("not enough items")
	}
	out := []int{}
	for _, p := range rand.Perm(len(items))[:k] {
		out = append(out, items[p])
	}
	sort.Ints(out)
	return out, nil
}
