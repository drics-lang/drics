package main

import (
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
)

type Config struct {
	name  string
	port  int
	debug bool
}

func load_config(path string) (Config, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return Config{}, errors.New("cannot read file")
	}
	var c Config
	seen := map[string]bool{}
	for i, line := range strings.Split(string(data), "\n") {
		n := i + 1
		t := strings.Trim(line, " ")
		if t == "" || strings.HasPrefix(t, "#") {
			continue
		}
		k, v, ok := strings.Cut(t, "=")
		k, v = strings.Trim(k, " "), strings.Trim(v, " ")
		if !ok || k == "" {
			return Config{}, fmt.Errorf("line %d: expected key = value", n)
		}
		switch k {
		case "name":
			c.name = v
		case "port":
			d := v
			if len(d) > 0 && (d[0] == '+' || d[0] == '-') {
				d = d[1:]
			}
			good := d != ""
			for _, ch := range d {
				if ch < '0' || ch > '9' {
					good = false
				}
			}
			p, err := strconv.Atoi(v)
			if !good || err != nil || p < 1 || p > 65535 {
				return Config{}, fmt.Errorf("line %d: invalid port", n)
			}
			c.port = p
		case "debug":
			if v != "true" && v != "false" {
				return Config{}, fmt.Errorf("line %d: invalid bool", n)
			}
			c.debug = v == "true"
		default:
			return Config{}, fmt.Errorf("line %d: unknown key %s", n, k)
		}
		seen[k] = true
	}
	for _, k := range []string{"name", "port", "debug"} {
		if !seen[k] {
			return Config{}, errors.New("missing key " + k)
		}
	}
	return c, nil
}
