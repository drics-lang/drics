package main

import "strings"

func palTable(s string) [][]int {
	n := len(s)
	dp := make([][]int, n+1)
	for i := range dp {
		dp[i] = make([]int, n+1)
	}
	for i := n - 1; i >= 0; i-- {
		dp[i][i+1] = 1
		for j := i + 2; j <= n; j++ {
			if s[i] == s[j-1] {
				dp[i][j] = dp[i+1][j-1] + 2
			} else if dp[i+1][j] > dp[i][j-1] {
				dp[i][j] = dp[i+1][j]
			} else {
				dp[i][j] = dp[i][j-1]
			}
		}
	}
	return dp
}

func palindrome_length(s string) int {
	if s == "" {
		return 0
	}
	return palTable(s)[0][len(s)]
}

func best_palindrome(s string) string {
	if s == "" {
		return ""
	}
	dp := palTable(s)
	i, j := 0, len(s)
	left := []byte{}
	mid := ""
	for i < j {
		need := dp[i][j]
		for ch := byte('a'); ch <= 'z'; ch++ {
			p := strings.IndexByte(s[i:j], ch)
			if p < 0 {
				continue
			}
			p += i
			q := i + strings.LastIndexByte(s[i:j], ch)
			if p < q && dp[p+1][q]+2 == need {
				left = append(left, ch)
				i, j = p+1, q
				break
			}
			if need == 1 {
				mid = string(ch)
				i = j
				break
			}
		}
	}
	right := make([]byte, len(left))
	for k := range left {
		right[len(left)-1-k] = left[k]
	}
	return string(left) + mid + string(right)
}
