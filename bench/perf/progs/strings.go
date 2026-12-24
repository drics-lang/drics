package main

import (
	"fmt"
	"strings"
	"unicode/utf8"
)

func main() {
	total := 0
	for range 20 {
		var parts []string
		for i := 0; i < 20_000; i++ {
			parts = append(parts, fmt.Sprintf("w%dx", i%97))
		}
		text := strings.Join(parts, ",")
		words := strings.Split(text, ",")
		for _, w := range words {
			total += utf8.RuneCountInString(w)
		}
		total += utf8.RuneCountInString(text)
	}
	fmt.Println(total)
}
