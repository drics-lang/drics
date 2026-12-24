package main

import "sort"

type Event struct {
	id      string
	ts      int
	payload string
}

func keep_latest(events []Event) []Event {
	latest := map[string]Event{}
	for _, e := range events {
		if old, ok := latest[e.id]; !ok || e.ts >= old.ts {
			latest[e.id] = e
		}
	}
	out := make([]Event, 0, len(latest))
	for _, e := range latest {
		out = append(out, e)
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].ts != out[j].ts {
			return out[i].ts < out[j].ts
		}
		return out[i].id < out[j].id
	})
	return out
}
