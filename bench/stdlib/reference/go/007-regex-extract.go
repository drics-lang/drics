package main

import (
	"fmt"
	"os"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	text := string(data)
	email := regexp.MustCompile(`[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}`)
	order := regexp.MustCompile(`\bORD-[0-9]{4}-[0-9]{6}\b`)
	amount := regexp.MustCompile(`\$[0-9]+(\.[0-9]{2})?`)
	set := map[string]bool{}
	for _, m := range email.FindAllString(text, -1) {
		set[strings.ToLower(m)] = true
	}
	var emails []string
	for e := range set {
		emails = append(emails, e)
	}
	sort.Strings(emails)
	var orders []string
	seen := map[string]bool{}
	for _, m := range order.FindAllString(text, -1) {
		if !seen[m] {
			seen[m] = true
			orders = append(orders, m)
		}
	}
	var cents int64
	for _, m := range amount.FindAllString(text, -1) {
		s := m[1:]
		whole, frac := s, ""
		if i := strings.Index(s, "."); i >= 0 {
			whole, frac = s[:i], s[i+1:]
		}
		w, _ := strconv.ParseInt(whole, 10, 64)
		cents += w * 100
		if frac != "" {
			f, _ := strconv.ParseInt(frac, 10, 64)
			cents += f
		}
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, "emails: %d\n", len(emails))
	for _, e := range emails {
		sb.WriteString(e + "\n")
	}
	fmt.Fprintf(&sb, "orders: %d\n", len(orders))
	for _, o := range orders {
		sb.WriteString(o + "\n")
	}
	fmt.Fprintf(&sb, "total: $%d.%02d\n", cents/100, cents%100)
	fmt.Print(sb.String())
}
