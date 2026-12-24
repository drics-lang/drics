package main

import "fmt"

func main() {
	n := int64(3_000_000)
	var total int64
	for i := int64(0); i < n; i++ {
		total += (i % 7) * i
	}
	fmt.Println(total)
}
