package main

import "fmt"

func fannkuch(n int) (int64, int64) {
	perm1 := make([]int, n)
	count := make([]int, n)
	for i := 0; i < n; i++ {
		perm1[i] = i
	}
	var maxFlips, checksum, permCount int64
	r := n
	for {
		for r != 1 {
			count[r-1] = r
			r--
		}
		perm := append([]int(nil), perm1...)
		var flips int64
		k := perm[0]
		for k != 0 {
			i, j := 0, k
			for i < j {
				perm[i], perm[j] = perm[j], perm[i]
				i++
				j--
			}
			flips++
			k = perm[0]
		}
		if flips > maxFlips {
			maxFlips = flips
		}
		if permCount%2 == 0 {
			checksum += flips
		} else {
			checksum -= flips
		}
		for {
			if r == n {
				return checksum, maxFlips
			}
			perm0 := perm1[0]
			for i := 0; i < r; i++ {
				perm1[i] = perm1[i+1]
			}
			perm1[r] = perm0
			count[r]--
			if count[r] > 0 {
				break
			}
			r++
		}
		permCount++
	}
}

func main() {
	var checksum, maxFlips int64
	for rep := 0; rep < 3; rep++ {
		c, m := fannkuch(8)
		checksum += c
		maxFlips += m
	}
	fmt.Println(checksum, maxFlips)
}
