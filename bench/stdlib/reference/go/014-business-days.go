package main

import (
	"fmt"
	"os"
	"regexp"
	"strings"
	"time"
)

var dateRe = regexp.MustCompile(`^[0-9]{4}-[0-9]{2}-[0-9]{2}$`)

func parse(s string) (time.Time, bool) {
	if !dateRe.MatchString(s) {
		return time.Time{}, false
	}
	t, err := time.Parse("2006-01-02", s)
	return t, err == nil
}

func fail(msg string) {
	fmt.Fprintln(os.Stderr, msg)
	os.Exit(1)
}

func main() {
	args := os.Args[1:]
	if len(args) != 3 {
		fail("usage: PROG FROM TO HOLIDAYS")
	}
	a, ok1 := parse(args[0])
	b, ok2 := parse(args[1])
	if !ok1 || !ok2 {
		fail("bad date")
	}
	if a.After(b) {
		fail("FROM is after TO")
	}
	data, err := os.ReadFile(args[2])
	if err != nil {
		fail(err.Error())
	}
	hol := map[time.Time]bool{}
	for n, line := range strings.Split(string(data), "\n") {
		if strings.TrimSpace(line) == "" || strings.HasPrefix(line, "#") {
			continue
		}
		ok := len(line) >= 10 && (len(line) == 10 || line[10] == ' ')
		var t time.Time
		if ok {
			t, ok = parse(line[:10])
		}
		if !ok {
			fail(fmt.Sprintf("line %d: bad holiday", n+1))
		}
		hol[t] = true
	}
	var keys []string
	months := map[string]int{}
	total := 0
	for d := a; !d.After(b); d = d.AddDate(0, 0, 1) {
		k := d.Format("2006-01")
		if _, ok := months[k]; !ok {
			keys = append(keys, k)
			months[k] = 0
		}
		if wd := d.Weekday(); wd != time.Saturday && wd != time.Sunday && !hol[d] {
			months[k]++
			total++
		}
	}
	n := b.AddDate(0, 0, 1)
	for n.Weekday() == time.Saturday || n.Weekday() == time.Sunday || hol[n] {
		n = n.AddDate(0, 0, 1)
	}
	for _, k := range keys {
		fmt.Printf("%s: %d\n", k, months[k])
	}
	fmt.Printf("total: %d\n", total)
	fmt.Printf("next: %s %s\n", n.Format("2006-01-02"), n.Format("Mon"))
}
