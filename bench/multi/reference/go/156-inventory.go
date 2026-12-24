package main

type Report struct {
	sold    int
	lost    int
	spoiled int
	orders  int
	stock   int
}

func stockRun(start, reorder_at, up_to, lead, shelf int, demand []int) (Report, []int) {
	if start < 0 || reorder_at < 0 || reorder_at >= up_to || lead < 1 || shelf < 1 {
		panic("precondition")
	}
	for _, d := range demand {
		if d < 0 {
			panic("precondition")
		}
	}
	type batch struct{ day, qty int }
	batches := []batch{}
	if start > 0 {
		batches = append(batches, batch{0, start})
	}
	due := map[int]int{}
	onOrder, stock := 0, start
	var rep Report
	levels := []int{}
	for d, want := range demand {
		for len(batches) > 0 && batches[0].day <= d-shelf {
			rep.spoiled += batches[0].qty
			stock -= batches[0].qty
			batches = batches[1:]
		}
		if q, ok := due[d]; ok {
			delete(due, d)
			batches = append(batches, batch{d, q})
			stock += q
			onOrder -= q
		}
		take := want
		if stock < take {
			take = stock
		}
		rep.sold += take
		rep.lost += want - take
		stock -= take
		for take > 0 {
			if batches[0].qty <= take {
				take -= batches[0].qty
				batches = batches[1:]
			} else {
				batches[0].qty -= take
				take = 0
			}
		}
		if stock+onOrder <= reorder_at {
			q := up_to - stock - onOrder
			due[d+lead] += q
			onOrder += q
			rep.orders++
		}
		levels = append(levels, stock)
	}
	rep.stock = stock
	return rep, levels
}

func run_stock(start int, reorder_at int, up_to int, lead int, shelf int, demand []int) Report {
	r, _ := stockRun(start, reorder_at, up_to, lead, shelf, demand)
	return r
}

func stock_by_day(start int, reorder_at int, up_to int, lead int, shelf int, demand []int) []int {
	_, l := stockRun(start, reorder_at, up_to, lead, shelf, demand)
	return l
}
