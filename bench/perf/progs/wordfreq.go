package main

import (
	"fmt"
	"sort"
	"strings"
)

func main() {
	syl := []string{"ka", "lo", "mi", "ne", "ru", "sa", "to", "vi"}
	var words []string
	seed := int64(11)
	for i := 0; i < 200_000; i++ {
		seed = (seed*1103515245 + 12345) % 2147483648
		r := seed / 65536
		c := (r / 64) % 10
		w := syl[r%8] + syl[(r/8)%8]
		if c < 8 {
			w = w + syl[c]
		}
		words = append(words, w)
	}
	text := strings.Join(words, " ")
	counts := map[string]int64{}
	for _, w := range strings.Fields(text) {
		counts[w]++
	}
	keys := make([]string, 0, len(counts))
	for k := range counts {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	var checksum, best int64
	for _, w := range keys {
		n := counts[w]
		checksum = (checksum*31 + n) % 1000000007
		if n > best {
			best = n
		}
	}
	fmt.Println(len(counts), best, checksum)
}
