package main

import (
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"strings"
	"time"
)

func main() {
	base := strings.TrimRight(os.Args[1], "/")
	client := &http.Client{Timeout: 10 * time.Second}
	seen := map[int64]int64{}
	var order []int64
	pages := 0
	var cursor *string
	for {
		q := "limit=50"
		if cursor != nil {
			q += "&cursor=" + url.QueryEscape(*cursor)
		}
		resp, err := client.Get(base + "/items?" + q)
		if err != nil {
			fmt.Fprintln(os.Stderr, "no answer:", err)
			os.Exit(1)
		}
		body, _ := io.ReadAll(resp.Body)
		resp.Body.Close()
		if resp.StatusCode != 200 {
			fmt.Fprintf(os.Stderr, "status %d\n", resp.StatusCode)
			os.Exit(1)
		}
		var page struct {
			Items []struct {
				ID    int64 `json:"id"`
				Value int64 `json:"value"`
			} `json:"items"`
			Next *string `json:"next_cursor"`
		}
		if err := json.Unmarshal(body, &page); err != nil {
			fmt.Fprintln(os.Stderr, "bad page:", err)
			os.Exit(1)
		}
		pages++
		for _, it := range page.Items {
			if _, ok := seen[it.ID]; !ok {
				seen[it.ID] = it.Value
				order = append(order, it.ID)
			}
		}
		if page.Next == nil {
			break
		}
		cursor = page.Next
	}
	var sum int64
	var best int64
	bestSet := false
	for _, id := range order {
		sum += seen[id]
		if !bestSet || seen[id] > seen[best] || (seen[id] == seen[best] && id < best) {
			best, bestSet = id, true
		}
	}
	fmt.Printf("pages: %d\nitems: %d\nsum: %d\n", pages, len(seen), sum)
	if bestSet {
		fmt.Printf("max: id %d (value %d)\n", best, seen[best])
	}
}
