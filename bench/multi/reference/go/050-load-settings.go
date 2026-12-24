package main

import (
	"errors"
	"fmt"
	"os"
	"strings"
)

func validName(n string) bool {
	if n == "" || (n[0] >= '0' && n[0] <= '9') {
		return false
	}
	for _, c := range n {
		if !(c == '_' || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9')) {
			return false
		}
	}
	return true
}

func expand_vars(text string, lookup func(string) *string) (string, error) {
	rs := []rune(text)
	var b strings.Builder
	for i := 0; i < len(rs); {
		if rs[i] == '$' && i+1 < len(rs) && rs[i+1] == '$' {
			b.WriteRune('$')
			i += 2
		} else if rs[i] == '$' && i+1 < len(rs) && rs[i+1] == '{' {
			end := -1
			for j := i + 2; j < len(rs); j++ {
				if rs[j] == '}' {
					end = j
					break
				}
			}
			if end < 0 {
				return "", fmt.Errorf("unclosed ${ at %d", i)
			}
			name := string(rs[i+2 : end])
			if !validName(name) {
				return "", fmt.Errorf("bad variable name: %q", name)
			}
			v := lookup(name)
			if v == nil {
				return "", errors.New("undefined variable: " + name)
			}
			b.WriteString(*v)
			i = end + 1
		} else {
			b.WriteRune(rs[i])
			i++
		}
	}
	return b.String(), nil
}

func load_settings(path string) (map[string]string, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, errors.New("cannot read " + path)
	}
	text := string(data)
	settings := map[string]string{}
	if text == "" {
		return settings, nil
	}
	lookup := func(n string) *string {
		if v, ok := settings[n]; ok {
			return &v
		}
		if v, ok := os.LookupEnv(n); ok {
			return &v
		}
		return nil
	}
	for i, line := range strings.Split(strings.TrimSuffix(text, "\n"), "\n") {
		t := strings.TrimSpace(line)
		if t == "" || strings.HasPrefix(t, "#") {
			continue
		}
		k, v, ok := strings.Cut(t, "=")
		if !ok {
			return nil, fmt.Errorf("line %d: missing =", i+1)
		}
		k, v = strings.TrimSpace(k), strings.TrimSpace(v)
		if !validName(k) {
			return nil, fmt.Errorf("line %d: bad key: \"%s\"", i+1, k)
		}
		x, err := expand_vars(v, lookup)
		if err != nil {
			return nil, fmt.Errorf("line %d: %s", i+1, err.Error())
		}
		settings[k] = x
	}
	return settings, nil
}
