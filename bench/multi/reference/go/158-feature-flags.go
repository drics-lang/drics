package main

import (
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
)

func evalClause(flag, body, user string, groups map[string]bool) (bool, error) {
	if body == "" {
		return false, errors.New("empty clause")
	}
	if body == "on" {
		return true, nil
	}
	if body == "off" {
		return false, nil
	}
	for _, kind := range []string{"users", "groups"} {
		if strings.HasPrefix(body, kind+":") {
			names := strings.Split(body[len(kind)+1:], "|")
			hit := false
			for _, n := range names {
				if n == "" {
					return false, fmt.Errorf("empty name in %s", kind)
				}
				if kind == "users" && n == user || kind == "groups" && groups[n] {
					hit = true
				}
			}
			return hit, nil
		}
	}
	if strings.HasPrefix(body, "percent:") {
		n := body[len("percent:"):]
		ok := len(n) >= 1 && len(n) <= 3
		for i := 0; ok && i < len(n); i++ {
			ok = n[i] >= '0' && n[i] <= '9'
		}
		p := 0
		if ok {
			p, _ = strconv.Atoi(n)
			ok = p <= 100
		}
		if !ok {
			return false, fmt.Errorf("bad percent %s", n)
		}
		h := 0
		text := flag + ":" + user
		for i := 0; i < len(text); i++ {
			h = (h*31 + int(text[i])) % 1000003
		}
		return h%100 < p, nil
	}
	return false, fmt.Errorf("unknown clause %s", body)
}

func eval_rule(flag string, rule string, user string, groups []string) (bool, error) {
	gs := map[string]bool{}
	for _, g := range groups {
		gs[g] = true
	}
	res := true
	for _, clause := range strings.Split(rule, ";") {
		neg := strings.HasPrefix(clause, "!")
		body := clause
		if neg {
			body = clause[1:]
		}
		v, err := evalClause(flag, body, user, gs)
		if err != nil {
			return false, err
		}
		if neg {
			v = !v
		}
		res = res && v
	}
	return res, nil
}

func enabled_flags(flags []string, user string, groups []string) ([]string, error) {
	out := []string{}
	seen := map[string]bool{}
	for _, f := range flags {
		if seen[f] {
			continue
		}
		seen[f] = true
		rule, ok := os.LookupEnv("DRICSBENCH_FLAG_" + strings.ToUpper(f))
		if !ok {
			continue
		}
		on, err := eval_rule(f, rule, user, groups)
		if err != nil {
			return nil, fmt.Errorf("%s: %s", f, err.Error())
		}
		if on {
			out = append(out, f)
		}
	}
	return out, nil
}
