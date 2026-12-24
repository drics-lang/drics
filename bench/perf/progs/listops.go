package main

import (
	"fmt"
	"slices"
)

func main() {
	var stack []int64
	var total int64
	for i := int64(0); i < 2_000_000; i++ {
		stack = append(stack, i%1000)
		if i%3 == 2 {
			total += stack[len(stack)-1]
			stack = stack[:len(stack)-1]
		}
	}
	snapshot := slices.Clone(stack)
	for j := 0; j < 600_000; j++ {
		stack[j] = 0
		total += snapshot[j]
	}
	for len(stack) > 0 {
		total += stack[len(stack)-1]
		stack = stack[:len(stack)-1]
	}
	fmt.Println(total, len(snapshot), len(stack))
}
