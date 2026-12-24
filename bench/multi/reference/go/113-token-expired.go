package main

import (
	"fmt"
	"strconv"
	"strings"
	"time"
)

func expired_tokens(tokens []string) ([]string, error) {
	now := time.Now().UnixMilli()
	out := []string{}
	for i, tok := range tokens {
		name, expiry, found := strings.Cut(tok, ":")
		ok := found && name != "" && expiry != ""
		for _, c := range expiry {
			if c < '0' || c > '9' {
				ok = false
			}
		}
		if !ok {
			return nil, fmt.Errorf("bad token %d", i)
		}
		when, err := strconv.ParseInt(expiry, 10, 64)
		if err != nil {
			return nil, fmt.Errorf("bad token %d", i)
		}
		if when <= now {
			out = append(out, name)
		}
	}
	return out, nil
}
