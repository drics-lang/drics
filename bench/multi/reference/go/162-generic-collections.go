package main

import (
	"fmt"
	"sort"
)

type Sale struct {
	region  string
	product string
	units   int
	price   int
}

type entry struct {
	key   string
	total int
}

func group_totals(sales []Sale, key func(Sale) string, amount func(Sale) int) map[string]int {
	out := map[string]int{}
	for _, s := range sales {
		out[key(s)] += amount(s)
	}
	return out
}

func ranked(totals map[string]int) []entry {
	es := make([]entry, 0, len(totals))
	for k, v := range totals {
		es = append(es, entry{k, v})
	}
	sort.Slice(es, func(i, j int) bool {
		if es[i].total != es[j].total {
			return es[i].total > es[j].total
		}
		return es[i].key < es[j].key
	})
	return es
}

func top_n(totals map[string]int, n int) []string {
	if n < 0 {
		panic("precondition failed: n >= 0")
	}
	out := []string{}
	for i, e := range ranked(totals) {
		if i >= n {
			break
		}
		out = append(out, fmt.Sprintf("%s=%d", e.key, e.total))
	}
	return out
}

func sales_report(sales []Sale, key func(Sale) string, amount func(Sale) int, n int) []string {
	if n < 0 {
		panic("precondition failed: n >= 0")
	}
	totals := group_totals(sales, key, amount)
	out := top_n(totals, n)
	es := ranked(totals)
	sum := 0
	for _, e := range es {
		sum += e.total
	}
	if len(es) > n {
		rest := 0
		for _, e := range es[n:] {
			rest += e.total
		}
		out = append(out, fmt.Sprintf("others=%d groups=%d", rest, len(es)-n))
	}
	return append(out, fmt.Sprintf("total=%d", sum))
}
