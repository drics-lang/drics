package main

import (
	"errors"
	"fmt"
	"os"
	"strings"
)

func find_on_path(var_name string, name string) (string, error) {
	if name == "" || strings.Contains(name, "/") {
		return "", errors.New("bad name")
	}
	value, ok := os.LookupEnv(var_name)
	if !ok {
		return "", fmt.Errorf("%s is not set", var_name)
	}
	for _, entry := range strings.Split(value, ":") {
		dir := entry
		if dir == "" {
			dir = "."
		}
		cand := dir + "/" + name
		if strings.HasSuffix(dir, "/") {
			cand = dir + name
		}
		if st, err := os.Stat(cand); err == nil && !st.IsDir() {
			if _, err := os.ReadFile(cand); err == nil {
				return cand, nil
			}
		}
	}
	return "", fmt.Errorf("%s not found", name)
}
