package main

import (
	"os"
	"strings"
)

func env_list(name string, fallback []string) []string {
	value, ok := os.LookupEnv(name)
	if !ok {
		return fallback
	}
	out := []string{}
	for _, part := range strings.Split(value, ",") {
		if item := strings.Trim(part, " "); item != "" {
			out = append(out, item)
		}
	}
	return out
}
