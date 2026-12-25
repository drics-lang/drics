package main

import (
	"fmt"
	"math/big"
)

func main() {
	n := int64(20000)
	f := big.NewInt(1)
	for i := int64(1); i <= n; i++ {
		f.Mul(f, big.NewInt(i))
	}
	digits := f.String()
	var total int64
	for i := 0; i < len(digits); i++ {
		total += int64(digits[i] - '0')
	}
	fmt.Println(len(digits), total)
}
