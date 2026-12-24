package main

import (
	"errors"
	"fmt"
	"sort"
)

type Customer struct {
	arrive  int
	service int
}

type QueueStats struct {
	total_wait int
	max_wait   int
	finish     int
}

func simulate_queue(customers []Customer, tellers int) (QueueStats, error) {
	if tellers < 1 {
		return QueueStats{}, errors.New("no tellers")
	}
	for i, c := range customers {
		if c.arrive < 0 || c.service < 1 {
			return QueueStats{}, fmt.Errorf("bad customer %d", i)
		}
	}
	order := make([]int, len(customers))
	for i := range order {
		order[i] = i
	}
	sort.SliceStable(order, func(a, b int) bool { return customers[order[a]].arrive < customers[order[b]].arrive })
	free := make([]int, tellers)
	var s QueueStats
	for _, i := range order {
		c := customers[i]
		k := 0
		for j := 1; j < tellers; j++ {
			if free[j] < free[k] {
				k = j
			}
		}
		start := max(c.arrive, free[k])
		free[k] = start + c.service
		wait := start - c.arrive
		s.total_wait += wait
		s.max_wait = max(s.max_wait, wait)
		s.finish = max(s.finish, free[k])
	}
	return s, nil
}
