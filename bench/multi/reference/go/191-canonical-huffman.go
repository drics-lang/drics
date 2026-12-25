package main

import (
	"errors"
	"fmt"
	"sort"
	"strconv"
	"strings"
	"unicode/utf8"
)

func canonical_codes(lengths map[string]int) (map[string]string, error) {
	if len(lengths) == 0 {
		return nil, errors.New("no symbols")
	}
	syms := []string{}
	for s := range lengths {
		syms = append(syms, s)
	}
	sort.Strings(syms)
	for _, s := range syms {
		if utf8.RuneCountInString(s) != 1 {
			return nil, fmt.Errorf("bad symbol %s", s)
		}
	}
	for _, s := range syms {
		if n := lengths[s]; n < 1 || n > 30 {
			return nil, fmt.Errorf("bad length for %s", s)
		}
	}
	kraft := 0
	for _, s := range syms {
		kraft += 1 << (30 - lengths[s])
	}
	if kraft > 1<<30 {
		return nil, errors.New("over-subscribed")
	}
	order := append([]string{}, syms...)
	sort.SliceStable(order, func(i, j int) bool { return lengths[order[i]] < lengths[order[j]] })
	out := map[string]string{}
	code, prev := 0, lengths[order[0]]
	for k, s := range order {
		n := lengths[s]
		if k > 0 {
			code = (code + 1) << (n - prev)
		}
		prev = n
		b := strconv.FormatInt(int64(code), 2)
		out[s] = strings.Repeat("0", n-len(b)) + b
	}
	return out, nil
}

func decode_canonical(bits string, lengths map[string]int) (string, error) {
	codes, err := canonical_codes(lengths)
	if err != nil {
		return "", err
	}
	for i, c := range []rune(bits) {
		if c != '0' && c != '1' {
			return "", fmt.Errorf("bad bit at %d", i)
		}
	}
	back := map[string]string{}
	longest := 0
	for s, c := range codes {
		back[c] = s
		if len(c) > longest {
			longest = len(c)
		}
	}
	var out strings.Builder
	cur := ""
	start := 0
	for i := 0; i < len(bits); i++ {
		if cur == "" {
			start = i
		}
		cur += bits[i : i+1]
		if s, ok := back[cur]; ok {
			out.WriteString(s)
			cur = ""
		} else if len(cur) >= longest {
			return "", fmt.Errorf("invalid code at %d", start)
		}
	}
	if cur != "" {
		return "", fmt.Errorf("truncated at %d", start)
	}
	return out.String(), nil
}
