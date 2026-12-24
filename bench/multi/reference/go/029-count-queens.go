package main

func count_queens(n int) int {
	if n < 0 || n > 8 {
		panic("precondition: 0 <= n <= 8")
	}
	cols := make([]bool, n)
	d1 := make([]bool, 2*n+1)
	d2 := make([]bool, 2*n+1)
	var rec func(r int) int
	rec = func(r int) int {
		if r == n {
			return 1
		}
		c := 0
		for k := 0; k < n; k++ {
			if !cols[k] && !d1[r+k] && !d2[r-k+n] {
				cols[k], d1[r+k], d2[r-k+n] = true, true, true
				c += rec(r + 1)
				cols[k], d1[r+k], d2[r-k+n] = false, false, false
			}
		}
		return c
	}
	return rec(0)
}
