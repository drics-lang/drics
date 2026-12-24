package main

import (
	"fmt"
	"os"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"
)

var months = []string{"Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"}

func f3(ms int64) string { return fmt.Sprintf("%d.%03d", ms/1000, ms%1000) }

type row struct {
	method, path, hour string
	status             int
	ms                 int64
}

func atoi(s string) int { n, _ := strconv.Atoi(s); return n }

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	re := regexp.MustCompile(`^(\S+) (\S+) (\S+) \[([0-9]{2})/(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)/([0-9]{4}):([0-9]{2}):([0-9]{2}):([0-9]{2}) ([+-][0-9]{4})\] "(\S+) (\S+) (\S+)" ([0-9]{3}) ([0-9]+|-) ([0-9]+(\.[0-9]{1,3})?)$`)
	var rows []row
	bad := 0
	for _, line := range strings.Split(string(data), "\n") {
		if line == "" {
			continue
		}
		g := re.FindStringSubmatch(line)
		if g == nil {
			bad++
			continue
		}
		mon := 0
		for i, m := range months {
			if m == g[5] {
				mon = i + 1
			}
		}
		off := atoi(g[10][1:3])*60 + atoi(g[10][3:5])
		if g[10][0] == '-' {
			off = -off
		}
		t := time.Date(atoi(g[6]), time.Month(mon), atoi(g[4]), atoi(g[7]), atoi(g[8]), atoi(g[9]), 0, time.UTC)
		t = t.Add(-time.Duration(off) * time.Minute)
		tm := g[16]
		whole, frac := tm, ""
		if i := strings.Index(tm, "."); i >= 0 {
			whole, frac = tm[:i], tm[i+1:]
		}
		ms := int64(atoi(whole))*1000 + int64(atoi((frac + "000")[:3]))
		path := g[12]
		if i := strings.Index(path, "?"); i >= 0 {
			path = path[:i]
		}
		rows = append(rows, row{g[11], path, t.Format("2006-01-02 15"), atoi(g[14]), ms})
	}
	if len(rows) == 0 {
		fmt.Printf("requests: 0\nmalformed: %d\n", bad)
		return
	}
	st, paths, hours := map[int]int{}, map[string]int{}, map[string]int{}
	slow := rows[0]
	var times []int64
	for _, r := range rows {
		st[r.status]++
		paths[r.path]++
		hours[r.hour]++
		if r.ms > slow.ms {
			slow = r
		}
		times = append(times, r.ms)
	}
	var codes []int
	for c := range st {
		codes = append(codes, c)
	}
	sort.Ints(codes)
	var sp []string
	for _, c := range codes {
		sp = append(sp, fmt.Sprintf("%d=%d", c, st[c]))
	}
	var ps []string
	for p := range paths {
		ps = append(ps, p)
	}
	sort.Slice(ps, func(i, j int) bool {
		if paths[ps[i]] != paths[ps[j]] {
			return paths[ps[i]] > paths[ps[j]]
		}
		return ps[i] < ps[j]
	})
	if len(ps) > 3 {
		ps = ps[:3]
	}
	var tp []string
	for _, p := range ps {
		tp = append(tp, fmt.Sprintf("%s (%d)", p, paths[p]))
	}
	sort.Slice(times, func(i, j int) bool { return times[i] < times[j] })
	k := (95*len(times) + 99) / 100
	var hs []string
	for h := range hours {
		hs = append(hs, h)
	}
	sort.Slice(hs, func(i, j int) bool {
		if hours[hs[i]] != hours[hs[j]] {
			return hours[hs[i]] > hours[hs[j]]
		}
		return hs[i] < hs[j]
	})
	fmt.Printf("requests: %d\n", len(rows))
	fmt.Println("status: " + strings.Join(sp, " "))
	fmt.Println("top paths: " + strings.Join(tp, ", "))
	fmt.Printf("slowest: %s %s %s\n", slow.method, slow.path, f3(slow.ms))
	fmt.Printf("p95: %s\n", f3(times[k-1]))
	fmt.Printf("busiest hour: %s:00 UTC (%d)\n", hs[0], hours[hs[0]])
	fmt.Printf("malformed: %d\n", bad)
}
