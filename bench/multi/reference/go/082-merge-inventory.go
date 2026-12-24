package main

import (
	"fmt"
	"sort"
)

type Stock struct {
	sku string
	qty int
}

func merge_inventory(a []Stock, b []Stock) ([]Stock, error) {
	totals := map[string]int{}
	for _, s := range append(append([]Stock{}, a...), b...) {
		totals[s.sku] += s.qty
	}
	skus := make([]string, 0, len(totals))
	for k := range totals {
		skus = append(skus, k)
	}
	sort.Strings(skus)
	out := []Stock{}
	for _, k := range skus {
		if totals[k] < 0 {
			return nil, fmt.Errorf("negative stock for %s", k)
		}
		if totals[k] != 0 {
			out = append(out, Stock{sku: k, qty: totals[k]})
		}
	}
	return out, nil
}
