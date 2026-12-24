package main

import (
	"errors"
	"fmt"
	"os"
	"sort"
	"strconv"
	"strings"
)

func isIntText(s string) bool {
	t := strings.TrimPrefix(s, "-")
	if len(t) < 1 || len(t) > 12 {
		return false
	}
	for i := 0; i < len(t); i++ {
		if t[i] < '0' || t[i] > '9' {
			return false
		}
	}
	return true
}

type prev struct {
	val     string
	present bool
}

func apply_commands(lines []string) (map[string]string, error) {
	store := map[string]string{}
	var tx []map[string]prev
	change := func(k string, v string, del bool) {
		if len(tx) > 0 {
			top := tx[len(tx)-1]
			if _, ok := top[k]; !ok {
				old, had := store[k]
				top[k] = prev{old, had}
			}
		}
		if del {
			delete(store, k)
		} else {
			store[k] = v
		}
	}
	for i, line := range lines {
		ln := i + 1
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		bad := fmt.Errorf("line %d: bad command", ln)
		switch line {
		case "begin":
			tx = append(tx, map[string]prev{})
			continue
		case "commit", "rollback":
			if len(tx) == 0 {
				return nil, fmt.Errorf("line %d: no transaction", ln)
			}
			top := tx[len(tx)-1]
			tx = tx[:len(tx)-1]
			if line == "rollback" {
				for k, p := range top {
					if p.present {
						store[k] = p.val
					} else {
						delete(store, k)
					}
				}
			} else if len(tx) > 0 {
				outer := tx[len(tx)-1]
				for k, p := range top {
					if _, ok := outer[k]; !ok {
						outer[k] = p
					}
				}
			}
			continue
		}
		cmd, rest, hasSp := strings.Cut(line, " ")
		if !hasSp {
			return nil, bad
		}
		switch cmd {
		case "set":
			k, v, ok := strings.Cut(rest, " ")
			if !ok || k == "" {
				return nil, bad
			}
			change(k, v, false)
		case "del":
			if rest == "" || strings.Contains(rest, " ") {
				return nil, bad
			}
			change(rest, "", true)
		case "incr":
			k, n, ok := strings.Cut(rest, " ")
			if !ok || k == "" || !isIntText(n) {
				return nil, bad
			}
			cur, had := store[k]
			if !had {
				cur = "0"
			}
			if !isIntText(cur) {
				return nil, fmt.Errorf("line %d: not an integer: %s", ln, k)
			}
			a, _ := strconv.Atoi(cur)
			b, _ := strconv.Atoi(n)
			change(k, strconv.Itoa(a+b), false)
		default:
			return nil, bad
		}
	}
	if len(tx) > 0 {
		return nil, errors.New("unclosed transaction")
	}
	return store, nil
}

func replay(commands_path string, snapshot_path string) (string, error) {
	data, err := os.ReadFile(commands_path)
	if err != nil {
		return "", fmt.Errorf("cannot read %s", commands_path)
	}
	lines := strings.Split(string(data), "\n")
	if lines[len(lines)-1] == "" {
		lines = lines[:len(lines)-1]
	}
	store, err := apply_commands(lines)
	if err != nil {
		return "", err
	}
	keys := make([]string, 0, len(store))
	for k := range store {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	var sb strings.Builder
	for _, k := range keys {
		sb.WriteString(k + "=" + store[k] + "\n")
	}
	if err := os.WriteFile(snapshot_path, []byte(sb.String()), 0o644); err != nil {
		return "", fmt.Errorf("cannot write %s", snapshot_path)
	}
	back, err := os.ReadFile(snapshot_path)
	if err != nil {
		return "", fmt.Errorf("cannot read %s", snapshot_path)
	}
	return string(back), nil
}
