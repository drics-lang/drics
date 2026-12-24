// Go's built-in map is a hash table, like Rust's HashMap in map.rs. The Go standard library has
// no ordered map, so there is no Go counterpart of map_btree.rs (Drics's Map is an ordered B-tree).
package main

import "fmt"

func main() {
	m := map[int64]int64{}
	seed := int64(7)
	for i := int64(0); i < 200_000; i++ {
		seed = (seed*1103515245 + 12345) % 2147483648
		m[seed%1_000_000] = i
	}
	var hits, total int64
	seed = 7
	for i := int64(0); i < 200_000; i++ {
		seed = (seed*1103515245 + 12345) % 2147483648
		k := (seed + i%2) % 1_000_000
		if v, ok := m[k]; ok {
			hits++
			total += v
		}
	}
	fmt.Println(len(m), hits, total)
}
