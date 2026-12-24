package main

import (
	"errors"
	"os"
	"strconv"
	"strings"
)

func port_from_env(name string) (int, error) {
	v, ok := os.LookupEnv(name)
	if !ok {
		return 8080, nil
	}
	v = strings.Trim(v, " ")
	d := v
	if len(d) > 0 && (d[0] == '+' || d[0] == '-') {
		d = d[1:]
	}
	good := d != ""
	for _, c := range d {
		if c < '0' || c > '9' {
			good = false
		}
	}
	if !good {
		return 0, errors.New("invalid port")
	}
	p, err := strconv.Atoi(v)
	if err != nil || p < 1 || p > 65535 {
		return 0, errors.New("port out of range")
	}
	return p, nil
}
