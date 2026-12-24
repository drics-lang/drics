package main

import (
	"errors"
	"fmt"
	"time"
)

func rate_limit(times []int, limit int, window int) ([]bool, error) {
	if limit < 1 || window < 1 {
		panic("precondition failed: limit >= 1 and window >= 1")
	}
	for i := 1; i < len(times); i++ {
		if times[i] < times[i-1] {
			return nil, fmt.Errorf("time goes backwards at index %d", i)
		}
	}
	out := make([]bool, len(times))
	var allowed []int
	head := 0
	for i, t := range times {
		for head < len(allowed) && allowed[head] <= t-window {
			head++
		}
		if len(allowed)-head < limit {
			allowed = append(allowed, t)
			out[i] = true
		}
	}
	return out, nil
}

func check_quota(history []int, limit int, window int) (bool, error) {
	if limit < 1 || window < 1 {
		panic("precondition failed: limit >= 1 and window >= 1")
	}
	now := int(time.Now().UnixMilli())
	for i := 1; i < len(history); i++ {
		if history[i] < history[i-1] {
			return false, fmt.Errorf("history not sorted at index %d", i)
		}
	}
	count := 0
	for _, u := range history {
		if u > now {
			return false, errors.New("history in the future")
		}
		if u > now-window {
			count++
		}
	}
	return count < limit, nil
}
