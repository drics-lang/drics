package main

import (
	"encoding/json"
	"fmt"
	"os"
	"sort"
	"time"
)

type Order struct {
	ID       string `json:"id"`
	Customer struct {
		ID   string `json:"id"`
		Name string `json:"name"`
	} `json:"customer"`
	Status  string `json:"status"`
	Created string `json:"created"`
	Items   []struct {
		Sku   string `json:"sku"`
		Qty   int64  `json:"qty"`
		Price int64  `json:"price_cents"`
	} `json:"items"`
}

type Top struct {
	ID    string `json:"id"`
	Name  string `json:"name"`
	Spent int64  `json:"spent_cents"`
}

func main() {
	data, err := os.ReadFile(os.Args[1])
	var orders []Order
	if err == nil {
		err = json.Unmarshal(data, &orders)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	enc := json.NewEncoder(os.Stdout)
	enc.SetEscapeHTML(false)
	if len(orders) == 0 {
		enc.Encode(map[string]interface{}{"orders": 0, "by_status": map[string]int{}, "revenue_cents": 0,
			"top_customers": []Top{}, "skus": []string{}, "first": nil, "last": nil, "busiest_day": nil})
		return
	}
	by := map[string]int{}
	spent := map[string]int64{}
	names := map[string]string{}
	skus := map[string]bool{}
	days := map[string]int{}
	var rev int64
	var first, last time.Time
	for i, o := range orders {
		by[o.Status]++
		if _, ok := names[o.Customer.ID]; !ok {
			names[o.Customer.ID] = o.Customer.Name
		}
		var total int64
		for _, it := range o.Items {
			skus[it.Sku] = true
			total += it.Qty * it.Price
		}
		if o.Status == "paid" {
			rev += total
			spent[o.Customer.ID] += total
		}
		t, err := time.Parse(time.RFC3339, o.Created)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		t = t.UTC()
		if i == 0 || t.Before(first) {
			first = t
		}
		if i == 0 || t.After(last) {
			last = t
		}
		days[t.Format("2006-01-02")]++
	}
	var ids []string
	for c := range spent {
		ids = append(ids, c)
	}
	sort.Slice(ids, func(i, j int) bool {
		if spent[ids[i]] != spent[ids[j]] {
			return spent[ids[i]] > spent[ids[j]]
		}
		return ids[i] < ids[j]
	})
	top := []Top{}
	for i, c := range ids {
		if i == 3 {
			break
		}
		top = append(top, Top{c, names[c], spent[c]})
	}
	sl := []string{}
	for s := range skus {
		sl = append(sl, s)
	}
	sort.Strings(sl)
	busy, bn := "", -1
	for d, n := range days {
		if n > bn || (n == bn && d < busy) {
			busy, bn = d, n
		}
	}
	f := "2006-01-02T15:04:05Z"
	enc.Encode(map[string]interface{}{"orders": len(orders), "by_status": by, "revenue_cents": rev, "top_customers": top,
		"skus": sl, "first": first.Format(f), "last": last.Format(f), "busiest_day": busy})
}
