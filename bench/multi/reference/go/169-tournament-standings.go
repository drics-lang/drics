package main

import (
	"fmt"
	"sort"
	"strings"
)

type Row struct {
	team     string
	played   int
	won      int
	drawn    int
	lost     int
	scored   int
	conceded int
	points   int
}

func goals(s string) (int, bool) {
	if len(s) < 1 || len(s) > 2 {
		return 0, false
	}
	n := 0
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return 0, false
		}
		n = n*10 + int(s[i]-'0')
	}
	return n, true
}

func scoreWord(w string) (int, int, bool) {
	a, b, ok := strings.Cut(w, "-")
	if !ok {
		return 0, 0, false
	}
	x, ok1 := goals(a)
	y, ok2 := goals(b)
	return x, y, ok1 && ok2
}

type match struct {
	home, away string
	g1, g2     int
}

func standings(results string) ([]Row, error) {
	rows := map[string]*Row{}
	var matches []match
	for i, line := range strings.Split(results, "\n") {
		if strings.Trim(line, " ") == "" {
			continue
		}
		words := strings.Fields(line)
		at, n := -1, 0
		var g1, g2 int
		for j, w := range words {
			if a, b, ok := scoreWord(w); ok {
				at, g1, g2 = j, a, b
				n++
			}
		}
		if n != 1 || at == 0 || at == len(words)-1 {
			return nil, fmt.Errorf("line %d: bad result", i+1)
		}
		home := strings.Join(words[:at], " ")
		away := strings.Join(words[at+1:], " ")
		if home == away {
			return nil, fmt.Errorf("line %d: team plays itself", i+1)
		}
		matches = append(matches, match{home, away, g1, g2})
		for _, side := range []struct {
			t    string
			f, a int
		}{{home, g1, g2}, {away, g2, g1}} {
			r, ok := rows[side.t]
			if !ok {
				r = &Row{team: side.t}
				rows[side.t] = r
			}
			r.played++
			r.scored += side.f
			r.conceded += side.a
			switch {
			case side.f > side.a:
				r.won++
				r.points += 3
			case side.f == side.a:
				r.drawn++
				r.points++
			default:
				r.lost++
			}
		}
	}
	same := func(a, b *Row) bool {
		return a.points == b.points && a.scored-a.conceded == b.scored-b.conceded && a.scored == b.scored
	}
	h2h := map[string]int{}
	for _, m := range matches {
		if !same(rows[m.home], rows[m.away]) {
			continue
		}
		switch {
		case m.g1 > m.g2:
			h2h[m.home] += 3
		case m.g1 < m.g2:
			h2h[m.away] += 3
		default:
			h2h[m.home]++
			h2h[m.away]++
		}
	}
	out := []Row{}
	for _, r := range rows {
		out = append(out, *r)
	}
	sort.Slice(out, func(i, j int) bool {
		a, b := out[i], out[j]
		if a.points != b.points {
			return a.points > b.points
		}
		if da, db := a.scored-a.conceded, b.scored-b.conceded; da != db {
			return da > db
		}
		if a.scored != b.scored {
			return a.scored > b.scored
		}
		if h2h[a.team] != h2h[b.team] {
			return h2h[a.team] > h2h[b.team]
		}
		return a.team < b.team
	})
	return out, nil
}
