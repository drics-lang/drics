package main

import (
	"errors"
	"fmt"
)

type Job struct {
	name  string
	days  int
	after []string
}

type Plan struct {
	finish int
	path   []string
}

func cpRun(jobs []Job) (map[string]Job, map[string]int, map[string]int, error) {
	for _, j := range jobs {
		if j.days < 1 {
			panic("precondition")
		}
	}
	by := map[string]Job{}
	for _, j := range jobs {
		if _, ok := by[j.name]; ok {
			return nil, nil, nil, fmt.Errorf("duplicate job %s", j.name)
		}
		by[j.name] = j
	}
	for _, j := range jobs {
		for _, a := range j.after {
			if _, ok := by[a]; !ok {
				return nil, nil, nil, fmt.Errorf("unknown job %s", a)
			}
		}
	}
	indeg := map[string]int{}
	users := map[string][]string{}
	for _, j := range jobs {
		seen := map[string]bool{}
		for _, a := range j.after {
			if !seen[a] {
				seen[a] = true
				indeg[j.name]++
				users[a] = append(users[a], j.name)
			}
		}
	}
	ready := []string{}
	for _, j := range jobs {
		if indeg[j.name] == 0 {
			ready = append(ready, j.name)
		}
	}
	start, finish := map[string]int{}, map[string]int{}
	done := 0
	for len(ready) > 0 {
		u := ready[len(ready)-1]
		ready = ready[:len(ready)-1]
		s := 0
		for _, a := range by[u].after {
			if finish[a] > s {
				s = finish[a]
			}
		}
		start[u] = s
		finish[u] = s + by[u].days
		done++
		for _, v := range users[u] {
			indeg[v]--
			if indeg[v] == 0 {
				ready = append(ready, v)
			}
		}
	}
	if done != len(jobs) {
		return nil, nil, nil, errors.New("cycle")
	}
	return by, start, finish, nil
}

func earliest_starts(jobs []Job) (map[string]int, error) {
	_, start, _, err := cpRun(jobs)
	if err != nil {
		return nil, err
	}
	return start, nil
}

func critical_path(jobs []Job) (Plan, error) {
	by, _, finish, err := cpRun(jobs)
	if err != nil {
		return Plan{}, err
	}
	if len(jobs) == 0 {
		return Plan{0, []string{}}, nil
	}
	pick := func(names []string) string {
		best := names[0]
		for _, n := range names[1:] {
			if finish[n] > finish[best] || (finish[n] == finish[best] && n < best) {
				best = n
			}
		}
		return best
	}
	all := []string{}
	for _, j := range jobs {
		all = append(all, j.name)
	}
	cur := pick(all)
	path := []string{cur}
	for len(by[cur].after) > 0 {
		cur = pick(by[cur].after)
		path = append(path, cur)
	}
	for i, j := 0, len(path)-1; i < j; i, j = i+1, j-1 {
		path[i], path[j] = path[j], path[i]
	}
	return Plan{finish[path[len(path)-1]], path}, nil
}
