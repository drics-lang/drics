package main

import "sort"

type Interval struct {
	lo int
	hi int
}

func merge_intervals(xs []Interval) []Interval {
	s := append([]Interval{}, xs...)
	sort.Slice(s, func(i, j int) bool { return s[i].lo < s[j].lo })
	out := []Interval{}
	for _, iv := range s {
		if len(out) > 0 && iv.lo <= out[len(out)-1].hi {
			if iv.hi > out[len(out)-1].hi {
				out[len(out)-1].hi = iv.hi
			}
		} else {
			out = append(out, iv)
		}
	}
	return out
}
