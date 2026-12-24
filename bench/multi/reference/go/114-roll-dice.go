package main

import (
	"errors"
	"math/rand/v2"
)

func roll_dice(count int, sides int) ([]int, error) {
	if count < 0 {
		return nil, errors.New("bad count")
	}
	if sides < 1 {
		return nil, errors.New("bad sides")
	}
	out := make([]int, count)
	for i := range out {
		out[i] = 1 + rand.IntN(sides)
	}
	return out, nil
}
