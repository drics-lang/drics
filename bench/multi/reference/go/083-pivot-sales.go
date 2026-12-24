package main

import (
	"errors"
	"fmt"
	"sort"
)

type Sale struct {
	region string
	month  int
	amount int
}

type PivotRow struct {
	region string
	cells  []int
	total  int
}

func pivot(sales []Sale, months int) ([]PivotRow, error) {
	if months < 1 {
		return nil, errors.New("no months")
	}
	for i, s := range sales {
		if s.month < 1 || s.month > months {
			return nil, fmt.Errorf("sale %d: bad month", i+1)
		}
		if s.amount < 0 {
			return nil, fmt.Errorf("sale %d: negative amount", i+1)
		}
	}
	by := map[string][]int{}
	all := make([]int, months)
	for _, s := range sales {
		cells, ok := by[s.region]
		if !ok {
			cells = make([]int, months)
			by[s.region] = cells
		}
		cells[s.month-1] += s.amount
		all[s.month-1] += s.amount
	}
	sum := func(xs []int) int {
		t := 0
		for _, x := range xs {
			t += x
		}
		return t
	}
	rows := []PivotRow{}
	for r, cells := range by {
		rows = append(rows, PivotRow{region: r, cells: cells, total: sum(cells)})
	}
	sort.Slice(rows, func(i, j int) bool {
		if rows[i].total != rows[j].total {
			return rows[i].total > rows[j].total
		}
		return rows[i].region < rows[j].region
	})
	rows = append(rows, PivotRow{region: "*", cells: all, total: sum(all)})
	return rows, nil
}
