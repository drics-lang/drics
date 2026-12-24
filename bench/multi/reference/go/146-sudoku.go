package main

import "errors"

func sudokuValidShape(rows []string) bool {
	if len(rows) != 9 {
		return false
	}
	for _, r := range rows {
		if len(r) != 9 {
			return false
		}
	}
	return true
}

func candidates(rows []string, r int, c int) string {
	if !sudokuValidShape(rows) || r < 0 || r >= 9 || c < 0 || c >= 9 {
		panic("precondition")
	}
	for _, row := range rows {
		for i := 0; i < 9; i++ {
			if !(row[i] == '.' || (row[i] >= '1' && row[i] <= '9')) {
				panic("precondition")
			}
		}
	}
	if rows[r][c] != '.' {
		return ""
	}
	used := map[byte]bool{}
	for k := 0; k < 9; k++ {
		used[rows[r][k]] = true
		used[rows[k][c]] = true
	}
	br, bc := r/3*3, c/3*3
	for i := 0; i < 3; i++ {
		for j := 0; j < 3; j++ {
			used[rows[br+i][bc+j]] = true
		}
	}
	out := []byte{}
	for d := byte('1'); d <= '9'; d++ {
		if !used[d] {
			out = append(out, d)
		}
	}
	return string(out)
}

func solve_sudoku(rows []string) ([]string, error) {
	if !sudokuValidShape(rows) {
		return nil, errors.New("bad shape")
	}
	for _, row := range rows {
		for i := 0; i < 9; i++ {
			if !(row[i] == '.' || (row[i] >= '1' && row[i] <= '9')) {
				return nil, errors.New("bad character")
			}
		}
	}
	var g [9][9]int
	var ru, cu, bu [9][10]bool
	type cell struct{ r, c int }
	empty := []cell{}
	for r := 0; r < 9; r++ {
		for c := 0; c < 9; c++ {
			if rows[r][c] == '.' {
				empty = append(empty, cell{r, c})
				continue
			}
			d := int(rows[r][c] - '0')
			b := r/3*3 + c/3
			if ru[r][d] || cu[c][d] || bu[b][d] {
				return nil, errors.New("invalid puzzle")
			}
			g[r][c] = d
			ru[r][d], cu[c][d], bu[b][d] = true, true, true
		}
	}
	k := 0
	for k >= 0 && k < len(empty) {
		r, c := empty[k].r, empty[k].c
		b := r/3*3 + c/3
		d := g[r][c]
		if d > 0 {
			ru[r][d], cu[c][d], bu[b][d] = false, false, false
		}
		d++
		for d <= 9 && (ru[r][d] || cu[c][d] || bu[b][d]) {
			d++
		}
		if d <= 9 {
			g[r][c] = d
			ru[r][d], cu[c][d], bu[b][d] = true, true, true
			k++
		} else {
			g[r][c] = 0
			k--
		}
	}
	if k < 0 {
		return nil, errors.New("no solution")
	}
	out := make([]string, 9)
	for r := 0; r < 9; r++ {
		bs := make([]byte, 9)
		for c := 0; c < 9; c++ {
			bs[c] = byte('0' + g[r][c])
		}
		out[r] = string(bs)
	}
	return out, nil
}
