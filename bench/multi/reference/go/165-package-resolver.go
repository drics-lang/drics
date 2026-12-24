package main

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
)

type Release struct {
	name    string
	version string
	deps    []string
}

type ver [3]int

func parseVer(v string) (ver, error) {
	var out ver
	parts := strings.Split(v, ".")
	if len(parts) != 3 {
		return out, fmt.Errorf("bad version %s", v)
	}
	for i, p := range parts {
		if len(p) < 1 || len(p) > 6 {
			return out, fmt.Errorf("bad version %s", v)
		}
		for j := 0; j < len(p); j++ {
			if p[j] < '0' || p[j] > '9' {
				return out, fmt.Errorf("bad version %s", v)
			}
		}
		out[i], _ = strconv.Atoi(p)
	}
	return out, nil
}

func cmpVer(a, b ver) int {
	for i := 0; i < 3; i++ {
		if a[i] != b[i] {
			if a[i] < b[i] {
				return -1
			}
			return 1
		}
	}
	return 0
}

func satisfies(version string, constraint string) (bool, error) {
	v, err := parseVer(version)
	if err != nil {
		return false, err
	}
	if constraint == "*" {
		return true, nil
	}
	all := true
	for _, comp := range strings.Split(constraint, ",") {
		op := ""
		for _, o := range []string{">=", "<=", ">", "<", "=", "^"} {
			if strings.HasPrefix(comp, o) {
				op = o
				break
			}
		}
		if op == "" {
			return false, fmt.Errorf("bad constraint %s", constraint)
		}
		w, err := parseVer(comp[len(op):])
		if err != nil {
			return false, err
		}
		c := cmpVer(v, w)
		var h bool
		switch op {
		case ">=":
			h = c >= 0
		case "<=":
			h = c <= 0
		case ">":
			h = c > 0
		case "<":
			h = c < 0
		case "=":
			h = c == 0
		default:
			var up ver
			if w[0] > 0 {
				up = ver{w[0] + 1, 0, 0}
			} else if w[1] > 0 {
				up = ver{0, w[1] + 1, 0}
			} else {
				up = ver{0, 0, w[2] + 1}
			}
			h = c >= 0 && cmpVer(v, up) < 0
		}
		all = all && h
	}
	return all, nil
}

type pending struct{ req, who string }

type choice struct {
	rel Release
	by  string
}

func resolve(releases []Release, root []string) ([]string, error) {
	byName := map[string][]Release{}
	for _, r := range releases {
		byName[r.name] = append(byName[r.name], r)
	}
	chosen := map[string]choice{}
	queue := []pending{}
	for _, r := range root {
		queue = append(queue, pending{r, "root"})
	}
	for i := 0; i < len(queue); i++ {
		p := queue[i]
		parts := strings.Split(p.req, " ")
		if len(parts) != 2 || parts[0] == "" {
			return nil, fmt.Errorf("bad requirement %s", p.req)
		}
		name, cons := parts[0], parts[1]
		if c, ok := chosen[name]; ok {
			s, err := satisfies(c.rel.version, cons)
			if err != nil {
				return nil, err
			}
			if !s {
				return nil, fmt.Errorf("conflict: %s@%s chosen by %s does not satisfy %s from %s", name, c.rel.version, c.by, cons, p.who)
			}
			continue
		}
		cands, ok := byName[name]
		if !ok {
			return nil, fmt.Errorf("unknown package %s from %s", name, p.who)
		}
		var best *Release
		var bestV ver
		for j := range cands {
			s, err := satisfies(cands[j].version, cons)
			if err != nil {
				return nil, err
			}
			if !s {
				continue
			}
			v, _ := parseVer(cands[j].version)
			if best == nil || cmpVer(v, bestV) > 0 {
				best, bestV = &cands[j], v
			}
		}
		if best == nil {
			return nil, fmt.Errorf("no version of %s satisfies %s from %s", name, cons, p.who)
		}
		chosen[name] = choice{*best, p.who}
		for _, d := range best.deps {
			queue = append(queue, pending{d, name + "@" + best.version})
		}
	}
	names := make([]string, 0, len(chosen))
	for n := range chosen {
		names = append(names, n)
	}
	sort.Strings(names)
	out := []string{}
	for _, n := range names {
		out = append(out, n+"@"+chosen[n].rel.version)
	}
	return out, nil
}
