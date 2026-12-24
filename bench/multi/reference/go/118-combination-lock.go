package main

import (
	"fmt"
	"slices"
)

type LockState int

const (
	Locked LockState = iota
	Unlocked
	Alarm
)

func lock_trace(code []int, keys []int) ([]LockState, error) {
	for i, k := range keys {
		if k < -1 || k > 9 {
			return nil, fmt.Errorf("bad key at %d", i)
		}
	}
	state := Locked
	buffer := []int{}
	failures := 0
	out := []LockState{}
	for _, k := range keys {
		switch state {
		case Locked:
			if k == -1 {
				buffer = buffer[:0]
			} else {
				buffer = append(buffer, k)
				if len(buffer) == len(code) {
					if slices.Equal(buffer, code) {
						state = Unlocked
						failures = 0
					} else {
						failures++
						if failures == 3 {
							state = Alarm
						}
					}
					buffer = buffer[:0]
				}
			}
		case Unlocked:
			if k == -1 {
				state = Locked
				buffer = buffer[:0]
			}
		}
		out = append(out, state)
	}
	return out, nil
}
