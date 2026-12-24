package main

import (
	"errors"
	"fmt"
	"os"
	"sort"
	"strconv"
	"strings"
)

type LogEntry struct {
	time    int
	level   Lvl
	source  string
	message string
}

type Lvl int

const (
	Debug Lvl = iota
	Info
	Warning
	Critical
)

var levelNames = map[string]Lvl{"DEBUG": Debug, "INFO": Info, "WARNING": Warning, "CRITICAL": Critical}

func allDigits(s string) bool {
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return false
		}
	}
	return true
}

func parse_log_line(line string) (LogEntry, error) {
	sp := strings.IndexByte(line, ' ')
	if sp < 0 {
		return LogEntry{}, errors.New("missing level")
	}
	t := line[:sp]
	if len(t) < 1 || len(t) > 9 || !allDigits(t) {
		return LogEntry{}, errors.New("bad time")
	}
	rest := line[sp+1:]
	sp2 := strings.IndexByte(rest, ' ')
	if sp2 < 0 {
		return LogEntry{}, errors.New("missing source")
	}
	lv, ok := levelNames[rest[:sp2]]
	if !ok {
		return LogEntry{}, fmt.Errorf("bad level %s", rest[:sp2])
	}
	rest = rest[sp2+1:]
	c := strings.Index(rest, ": ")
	if c < 0 {
		return LogEntry{}, errors.New("missing message")
	}
	src := rest[:c]
	if src == "" {
		return LogEntry{}, errors.New("bad source")
	}
	for i := 0; i < len(src); i++ {
		ch := src[i]
		if !(ch >= 'a' && ch <= 'z' || ch >= '0' && ch <= '9' || ch == '-') {
			return LogEntry{}, errors.New("bad source")
		}
	}
	n, _ := strconv.Atoi(t)
	return LogEntry{time: n, level: lv, source: src, message: rest[c+2:]}, nil
}

type srcStats struct{ n, w, c, first, last int }

func analyze_logs(index_path string) ([]string, error) {
	data, err := os.ReadFile(index_path)
	if err != nil {
		return nil, fmt.Errorf("cannot read %s", index_path)
	}
	folder := index_path[:strings.LastIndex(index_path, "/")+1]
	var names []string
	seen := map[string]bool{}
	for _, ln := range strings.Split(string(data), "\n") {
		n := strings.Trim(ln, " \t")
		if n != "" && !seen[n] {
			seen[n] = true
			names = append(names, n)
		}
	}
	stats := map[string]*srcStats{}
	total := 0
	for _, name := range names {
		b, err := os.ReadFile(folder + name)
		if err != nil {
			return nil, fmt.Errorf("cannot read %s", name)
		}
		for i, ln := range strings.Split(string(b), "\n") {
			if strings.Trim(ln, " ") == "" {
				continue
			}
			e, err := parse_log_line(ln)
			if err != nil {
				return nil, fmt.Errorf("%s:%d: %s", name, i+1, err.Error())
			}
			s, ok := stats[e.source]
			if !ok {
				s = &srcStats{first: e.time, last: e.time}
				stats[e.source] = s
			}
			s.n++
			if e.level == Warning {
				s.w++
			}
			if e.level == Critical {
				s.c++
			}
			s.first = min(s.first, e.time)
			s.last = max(s.last, e.time)
			total++
		}
	}
	keys := make([]string, 0, len(stats))
	for k := range stats {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	out := []string{}
	for _, k := range keys {
		s := stats[k]
		out = append(out, fmt.Sprintf("%s entries=%d warning=%d critical=%d first=%d last=%d", k, s.n, s.w, s.c, s.first, s.last))
	}
	out = append(out, fmt.Sprintf("TOTAL entries=%d files=%d", total, len(names)))
	return out, nil
}
