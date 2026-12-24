package main

import (
	"encoding/json"
	"fmt"
	"io"
	"math"
	"net/http"
	"net/url"
	"os"
	"strings"
	"time"
)

func fail(code int, msg string) {
	fmt.Fprintln(os.Stderr, msg)
	os.Exit(code)
}

func main() {
	city := os.Args[1]
	base, key := os.Getenv("WEATHER_URL"), os.Getenv("WEATHER_KEY")
	if base == "" || key == "" {
		fail(1, "WEATHER_URL and WEATHER_KEY must be set")
	}
	req, err := http.NewRequest("GET", strings.TrimRight(base, "/")+"/v1/current?city="+url.QueryEscape(city), nil)
	if err != nil {
		fail(1, err.Error())
	}
	req.Header.Set("authorization", "Bearer "+key)
	resp, err := (&http.Client{Timeout: 10 * time.Second}).Do(req)
	if err != nil {
		fail(1, "no answer: "+err.Error())
	}
	body, _ := io.ReadAll(resp.Body)
	resp.Body.Close()
	switch resp.StatusCode {
	case 200:
	case 404:
		fail(2, "unknown city: "+city)
	case 401:
		fail(3, "bad key")
	default:
		fail(1, fmt.Sprintf("status %d", resp.StatusCode))
	}
	var w struct {
		City       *string  `json:"city"`
		Temp       *float64 `json:"temp_c"`
		Conditions *string  `json:"conditions"`
		Wind       *float64 `json:"wind_kph"`
	}
	if json.Unmarshal(body, &w) != nil || w.City == nil || w.Temp == nil || w.Conditions == nil || w.Wind == nil {
		fail(1, "bad answer")
	}
	fmt.Printf("%s: %.1f C, %s, wind %d km/h\n", *w.City, *w.Temp, *w.Conditions, int64(math.Round(*w.Wind)))
}
