package main

import "fmt"

func fib(n int64) int64 {
	if n < 2 {
		return n
	}
	return fib(n-1) + fib(n-2)
}

func main() {
	var total int64
	for range 10 {
		total += fib(27)
	}
	fmt.Println(total)
}
