package main

import "strings"

func is_palindrome(text string) bool {
	rs := []rune(strings.ToLower(strings.ReplaceAll(text, " ", "")))
	for i, j := 0, len(rs)-1; i < j; i, j = i+1, j-1 {
		if rs[i] != rs[j] {
			return false
		}
	}
	return true
}
