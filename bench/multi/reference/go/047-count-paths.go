package main

import "fmt"

const mod = 1000000007

func count_paths(n int, step func(int) []int) (int, error) {
	memo := map[int]int{0: 1}
	var ways func(k int) (int, error)
	ways = func(k int) (int, error) {
		if v, ok := memo[k]; ok {
			return v, nil
		}
		s := 0
		for _, j := range step(k) {
			if j < 0 || j >= k {
				return 0, fmt.Errorf("bad step from %d to %d", k, j)
			}
			w, err := ways(j)
			if err != nil {
				return 0, err
			}
			s = (s + w) % mod
		}
		memo[k] = s
		return s, nil
	}
	return ways(n)
}
