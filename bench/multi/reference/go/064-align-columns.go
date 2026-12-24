package main

import (
	"fmt"
	"strings"
)

func align_columns(rows [][]string, aligns string) ([]string, error) {
	for _, c := range aligns {
		if c != 'l' && c != 'r' && c != 'c' {
			return nil, fmt.Errorf("bad alignment %c", c)
		}
	}
	ncols := 0
	for _, r := range rows {
		ncols = max(ncols, len(r))
	}
	widths := make([]int, ncols)
	for _, r := range rows {
		for j, cell := range r {
			widths[j] = max(widths[j], len(cell))
		}
	}
	out := []string{}
	for _, r := range rows {
		cells := make([]string, ncols)
		for j := 0; j < ncols; j++ {
			cell := ""
			if j < len(r) {
				cell = r[j]
			}
			a := byte('l')
			if j < len(aligns) {
				a = aligns[j]
			}
			pad := widths[j] - len(cell)
			switch a {
			case 'l':
				cells[j] = cell + strings.Repeat(" ", pad)
			case 'r':
				cells[j] = strings.Repeat(" ", pad) + cell
			default:
				cells[j] = strings.Repeat(" ", pad/2) + cell + strings.Repeat(" ", pad-pad/2)
			}
		}
		out = append(out, strings.TrimRight(strings.Join(cells, "  "), " "))
	}
	return out, nil
}
