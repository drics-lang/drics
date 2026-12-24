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

type commit struct {
	author string
	date   time.Time
	files  []struct {
		a, d int
		p    string
	}
}

func main() {
	args := os.Args[1:]
	var since *time.Time
	if len(args) == 3 && args[1] == "--since" {
		if !regexp.MustCompile(`^[0-9]{4}-[0-9]{2}-[0-9]{2}$`).MatchString(args[2]) {
			fmt.Fprintln(os.Stderr, "bad date")
			os.Exit(1)
		}
		t, err := time.Parse("2006-01-02", args[2])
		if err != nil {
			fmt.Fprintln(os.Stderr, "bad date")
			os.Exit(1)
		}
		since = &t
	} else if len(args) != 1 {
		fmt.Fprintln(os.Stderr, "usage: PROG LOG [--since DATE]")
		os.Exit(1)
	}
	data, err := os.ReadFile(args[0])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	commitRe := regexp.MustCompile(`^commit [0-9a-f]{40}( |$)`)
	numRe := regexp.MustCompile(`^([0-9]+|-)\t([0-9]+|-)\t(.+)$`)
	var commits []*commit
	var cur *commit
	for _, line := range strings.Split(string(data), "\n") {
		switch {
		case commitRe.MatchString(line):
			cur = &commit{}
			commits = append(commits, cur)
		case cur == nil || strings.HasPrefix(line, " ") || line == "":
		case strings.HasPrefix(line, "Author:"):
			cur.author = strings.TrimSpace(line[7:])
		case strings.HasPrefix(line, "Date:"):
			t, err := time.Parse(time.RFC3339, strings.TrimSpace(line[5:]))
			if err == nil {
				cur.date = t.UTC()
			}
		default:
			if m := numRe.FindStringSubmatch(line); m != nil {
				a, _ := strconv.Atoi(m[1])
				d, _ := strconv.Atoi(m[2])
				cur.files = append(cur.files, struct {
					a, d int
					p    string
				}{a, d, m[3]})
			}
		}
	}
	if since != nil {
		var kept []*commit
		for _, c := range commits {
			day := time.Date(c.date.Year(), c.date.Month(), c.date.Day(), 0, 0, 0, 0, time.UTC)
			if !day.Before(*since) {
				kept = append(kept, c)
			}
		}
		commits = kept
	}
	fmt.Printf("commits: %d\n", len(commits))
	if len(commits) == 0 {
		return
	}
	type st struct{ n, a, d int }
	authors := map[string]*st{}
	files := map[string]int{}
	minD, maxD := commits[0].date, commits[0].date
	for _, c := range commits {
		s := authors[c.author]
		if s == nil {
			s = &st{}
			authors[c.author] = s
		}
		s.n++
		seen := map[string]bool{}
		for _, f := range c.files {
			s.a += f.a
			s.d += f.d
			if !seen[f.p] {
				seen[f.p] = true
				files[f.p]++
			}
		}
		if c.date.Before(minD) {
			minD = c.date
		}
		if c.date.After(maxD) {
			maxD = c.date
		}
	}
	fmt.Printf("authors: %d\n", len(authors))
	var names []string
	for n := range authors {
		names = append(names, n)
	}
	sort.Slice(names, func(i, j int) bool {
		a, b := authors[names[i]], authors[names[j]]
		if a.n != b.n {
			return a.n > b.n
		}
		return names[i] < names[j]
	})
	for _, n := range names {
		s := authors[n]
		fmt.Printf("%s: %d commits, +%d -%d\n", n, s.n, s.a, s.d)
	}
	if len(files) > 0 {
		var ps []string
		for p := range files {
			ps = append(ps, p)
		}
		sort.Slice(ps, func(i, j int) bool {
			if files[ps[i]] != files[ps[j]] {
				return files[ps[i]] > files[ps[j]]
			}
			return ps[i] < ps[j]
		})
		if len(ps) > 3 {
			ps = ps[:3]
		}
		var parts []string
		for _, p := range ps {
			parts = append(parts, fmt.Sprintf("%s (%d)", p, files[p]))
		}
		fmt.Println("top files: " + strings.Join(parts, ", "))
	}
	fmt.Printf("range: %s .. %s\n", minD.Format("2006-01-02"), maxD.Format("2006-01-02"))
}
