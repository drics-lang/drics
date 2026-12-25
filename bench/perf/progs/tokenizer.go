package main

import (
	"fmt"
	"strconv"
	"strings"
)

func generate(n int64) string {
	var parts []string
	seed := int64(5)
	for i := int64(0); i < n; i++ {
		seed = (seed*1103515245 + 12345) % 2147483648
		r := seed / 65536
		flag := "null"
		switch r % 3 {
		case 0:
			flag = "true"
		case 1:
			flag = "false"
		}
		parts = append(parts, "{\"id\": "+strconv.FormatInt(i, 10)+", \"v\":"+
			strconv.FormatInt(seed%100000, 10)+",\"s\": \"w"+strconv.FormatInt(r%97, 10)+
			"\", \"ok\":"+flag+", \"t\": ["+strconv.FormatInt(r%10, 10)+","+
			strconv.FormatInt(r%1000, 10)+"]}")
	}
	return "[" + strings.Join(parts, ", ") + "]"
}

func main() {
	text := generate(15000)
	n := len(text)
	var tokens, strs, strLen, numbers, numSum, words int64
	i := 0
	for i < n {
		c := text[i]
		if c == ' ' {
			i++
		} else if c == '"' {
			i++
			start := i
			for text[i] != '"' {
				i++
			}
			strLen += int64(i - start)
			i++
			strs++
			tokens++
		} else if c >= '0' && c <= '9' {
			var v int64
			for i < n && text[i] >= '0' && text[i] <= '9' {
				v = v*10 + int64(text[i]-'0')
				i++
			}
			numbers++
			numSum = (numSum + v) % 1000000007
			tokens++
		} else if c >= 'a' && c <= 'z' {
			for i < n && text[i] >= 'a' && text[i] <= 'z' {
				i++
			}
			words++
			tokens++
		} else {
			tokens++
			i++
		}
	}
	fmt.Println(n, tokens, strs, strLen, numbers, numSum, words)
}
