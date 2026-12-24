package main

import (
	"errors"
	"strings"
)

type Setting struct {
	key   string
	value string
}

func parse_setting(line string) (Setting, error) {
	k, v, ok := strings.Cut(line, "=")
	if !ok {
		return Setting{}, errors.New("missing =")
	}
	k, v = strings.Trim(k, " "), strings.Trim(v, " ")
	if k == "" {
		return Setting{}, errors.New("empty key")
	}
	return Setting{key: k, value: v}, nil
}
