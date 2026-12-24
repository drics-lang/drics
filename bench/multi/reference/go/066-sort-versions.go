package main

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
)

type Version struct {
	major int
	minor int
	patch int
	pre   string
}

func allDigits(s string) bool {
	if s == "" {
		return false
	}
	for _, c := range s {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}

func preCharOK(c rune) bool {
	return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '-' || c == '.'
}

func parseVersion(text string) (Version, error) {
	core, pre, hasPre := strings.Cut(text, "-")
	parts := strings.Split(core, ".")
	if len(parts) != 3 {
		return Version{}, fmt.Errorf("expected major.minor.patch in %s", text)
	}
	for _, p := range parts {
		if !allDigits(p) {
			return Version{}, fmt.Errorf("bad number in %s", text)
		}
	}
	for _, p := range parts {
		if len(p) > 1 && p[0] == '0' {
			return Version{}, fmt.Errorf("leading zero in %s", text)
		}
	}
	if hasPre {
		bad := false
		for _, id := range strings.Split(pre, ".") {
			if id == "" {
				bad = true
			}
		}
		for _, c := range pre {
			if !preCharOK(c) {
				bad = true
			}
		}
		if bad {
			return Version{}, fmt.Errorf("bad pre-release in %s", text)
		}
	}
	nums := make([]int, 3)
	for i, p := range parts {
		nums[i], _ = strconv.Atoi(p)
	}
	return Version{major: nums[0], minor: nums[1], patch: nums[2], pre: pre}, nil
}

func cmpInt(a, b int) int {
	if a < b {
		return -1
	}
	if a > b {
		return 1
	}
	return 0
}

func cmpIdent(x, y string) int {
	xn, yn := allDigits(x), allDigits(y)
	switch {
	case xn && yn:
		a, _ := strconv.Atoi(x)
		b, _ := strconv.Atoi(y)
		return cmpInt(a, b)
	case xn:
		return -1
	case yn:
		return 1
	}
	return strings.Compare(x, y)
}

func precedence(a, b Version) int {
	if c := cmpInt(a.major, b.major); c != 0 {
		return c
	}
	if c := cmpInt(a.minor, b.minor); c != 0 {
		return c
	}
	if c := cmpInt(a.patch, b.patch); c != 0 {
		return c
	}
	if a.pre == "" || b.pre == "" {
		ea, eb := 0, 0
		if a.pre == "" {
			ea = 1
		}
		if b.pre == "" {
			eb = 1
		}
		return cmpInt(ea, eb)
	}
	xs, ys := strings.Split(a.pre, "."), strings.Split(b.pre, ".")
	for k := 0; k < len(xs) && k < len(ys); k++ {
		if c := cmpIdent(xs[k], ys[k]); c != 0 {
			return c
		}
	}
	return cmpInt(len(xs), len(ys))
}

func sort_versions(texts []string) ([]Version, error) {
	vs := []Version{}
	for _, t := range texts {
		v, err := parseVersion(t)
		if err != nil {
			return nil, err
		}
		vs = append(vs, v)
	}
	sort.SliceStable(vs, func(i, j int) bool { return precedence(vs[i], vs[j]) < 0 })
	return vs, nil
}
