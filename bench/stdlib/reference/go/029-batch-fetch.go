package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"net/http"
	"os"
	"strings"
	"sync"
	"time"
)

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	var urls []string
	for _, l := range strings.Split(string(data), "\n") {
		if l = strings.TrimSpace(l); l != "" {
			urls = append(urls, l)
		}
	}
	client := &http.Client{Timeout: 2 * time.Second,
		CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	lines := make([]string, len(urls))
	good := make([]bool, len(urls))
	var wg sync.WaitGroup
	sem := make(chan struct{}, 8)
	for i, u := range urls {
		wg.Add(1)
		go func(i int, u string) {
			defer wg.Done()
			sem <- struct{}{}
			defer func() { <-sem }()
			lines[i] = "ERR - - " + u
			resp, err := client.Get(u)
			if err != nil {
				return
			}
			body, err := io.ReadAll(resp.Body)
			resp.Body.Close()
			if err != nil {
				return
			}
			h := sha256.Sum256(body)
			lines[i] = fmt.Sprintf("%d %d %s %s", resp.StatusCode, len(body), hex.EncodeToString(h[:])[:12], u)
			good[i] = resp.StatusCode >= 200 && resp.StatusCode <= 299
		}(i, u)
	}
	wg.Wait()
	ok := 0
	for i := range urls {
		fmt.Println(lines[i])
		if good[i] {
			ok++
		}
	}
	fmt.Printf("ok: %d, failed: %d\n", ok, len(urls)-ok)
}
