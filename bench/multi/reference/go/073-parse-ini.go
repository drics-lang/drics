package main

import (
	"fmt"
	"strings"
)

func parse_ini(text string) (map[string]map[string]string, error) {
	res := map[string]map[string]string{}
	section := ""
	haveSection := false
	for i, raw := range strings.Split(text, "\n") {
		no := i + 1
		line := strings.Trim(raw, " ")
		if line == "" || line[0] == ';' || line[0] == '#' {
			continue
		}
		if line[0] == '[' {
			if len(line) < 2 || !strings.HasSuffix(line, "]") {
				return nil, fmt.Errorf("line %d: bad section header", no)
			}
			name := strings.Trim(line[1:len(line)-1], " ")
			if name == "" {
				return nil, fmt.Errorf("line %d: empty section name", no)
			}
			if _, ok := res[name]; !ok {
				res[name] = map[string]string{}
			}
			section, haveSection = name, true
			continue
		}
		k, v, found := strings.Cut(line, "=")
		if !found {
			return nil, fmt.Errorf("line %d: expected key = value", no)
		}
		key := strings.Trim(k, " ")
		if key == "" {
			return nil, fmt.Errorf("line %d: empty key", no)
		}
		if !haveSection {
			return nil, fmt.Errorf("line %d: key outside section", no)
		}
		if _, dup := res[section][key]; dup {
			return nil, fmt.Errorf("line %d: duplicate key %s", no, key)
		}
		res[section][key] = strings.Trim(v, " ")
	}
	return res, nil
}
