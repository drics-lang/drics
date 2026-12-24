package main

import (
	"fmt"
	"io"
	"net/http"
	"os"
	"regexp"
	"strconv"
	"strings"
	"time"
)

func main() {
	url := os.Args[1]
	delays := []time.Duration{100, 200, 400, 800}
	client := &http.Client{Timeout: 2 * time.Second}
	digits := regexp.MustCompile(`^[0-9]+$`)
	for n := 1; n <= 5; n++ {
		req, _ := http.NewRequest("GET", url, nil)
		req.Header.Set("x-attempt", strconv.Itoa(n))
		resp, err := client.Do(req)
		status := 0
		var body []byte
		var retryAfter = -1
		if err == nil {
			body, err = io.ReadAll(resp.Body)
			resp.Body.Close()
			if err == nil {
				status = resp.StatusCode
				if ra := strings.TrimSpace(resp.Header.Get("retry-after")); digits.MatchString(ra) {
					retryAfter, _ = strconv.Atoi(ra)
				}
			}
		}
		if status == 0 {
			fmt.Printf("attempt %d: error\n", n)
		} else {
			fmt.Printf("attempt %d: %d\n", n, status)
		}
		if status >= 200 && status <= 299 {
			s := string(body)
			fmt.Print(s)
			if !strings.HasSuffix(s, "\n") {
				fmt.Println()
			}
			return
		}
		if status != 0 && status != 429 && status != 500 && status != 502 && status != 503 && status != 504 {
			fmt.Printf("failed: %d\n", status)
			os.Exit(1)
		}
		if n < 5 {
			if status == 429 && retryAfter >= 0 {
				time.Sleep(time.Duration(retryAfter) * time.Second)
			} else {
				time.Sleep(delays[n-1] * time.Millisecond)
			}
		}
	}
	fmt.Println("gave up after 5 attempts")
	os.Exit(1)
}
