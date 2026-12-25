package main

import (
	"fmt"
	"strings"
)

func generate(n int, seed int64) string {
	letters := []string{"a", "c", "g", "t"}
	parts := []string{}
	for i := 0; i < n; i++ {
		seed = (seed*1103515245 + 12345) % 2147483648
		parts = append(parts, letters[(seed/65536)%4])
	}
	return strings.Join(parts, "")
}

func main() {
	a := generate(900, 1)
	b := generate(850, 2)
	n := len(a)
	m := len(b)
	first := []int64{}
	for j := 0; j <= m; j++ {
		first = append(first, int64(j))
	}
	table := [][]int64{first}
	for i := 1; i <= n; i++ {
		prev := table[i-1]
		row := []int64{int64(i)}
		for j := 1; j <= m; j++ {
			cost := int64(1)
			if a[i-1] == b[j-1] {
				cost = 0
			}
			row = append(row, min(prev[j]+1, row[j-1]+1, prev[j-1]+cost))
		}
		table = append(table, row)
	}
	var checksum int64
	for i := 0; i <= n; i++ {
		checksum = (checksum*31 + table[i][m]) % 1000000007
	}
	fmt.Println(table[n][m], checksum)
}
