package main

import "sort"

type Score struct {
	name   string
	points int
	time   int
}

func better(a, b Score) bool {
	if a.points != b.points {
		return a.points > b.points
	}
	if a.time != b.time {
		return a.time < b.time
	}
	return a.name < b.name
}

func top_k(scores []Score, k int) []string {
	best := map[string]Score{}
	for _, s := range scores {
		if b, ok := best[s.name]; !ok || better(s, b) {
			best[s.name] = s
		}
	}
	ranked := make([]Score, 0, len(best))
	for _, s := range best {
		ranked = append(ranked, s)
	}
	sort.Slice(ranked, func(i, j int) bool { return better(ranked[i], ranked[j]) })
	out := []string{}
	for i := 0; i < len(ranked) && i < k; i++ {
		out = append(out, ranked[i].name)
	}
	return out
}
