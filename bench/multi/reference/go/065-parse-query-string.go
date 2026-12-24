package main

import (
	"errors"
	"fmt"
	"strconv"
	"strings"
)

func isHex(c byte) bool {
	return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F')
}

func queryDecode(s string, offset int) (string, error) {
	var b strings.Builder
	for i := 0; i < len(s); {
		switch s[i] {
		case '+':
			b.WriteByte(' ')
			i++
		case '%':
			if i+3 > len(s) || !isHex(s[i+1]) || !isHex(s[i+2]) {
				return "", fmt.Errorf("bad escape at %d", offset+i)
			}
			code, _ := strconv.ParseInt(s[i+1:i+3], 16, 64)
			if code < 32 || code > 126 {
				return "", fmt.Errorf("bad escape at %d", offset+i)
			}
			b.WriteByte(byte(code))
			i += 3
		default:
			b.WriteByte(s[i])
			i++
		}
	}
	return b.String(), nil
}

func parse_query(text string) (map[string]string, error) {
	res := map[string]string{}
	pos := 0
	for _, piece := range strings.Split(text, "&") {
		start := pos
		pos += len(piece) + 1
		if piece == "" {
			continue
		}
		k, v, found := strings.Cut(piece, "=")
		key, err := queryDecode(k, start)
		if err != nil {
			return nil, err
		}
		val := ""
		if found {
			if val, err = queryDecode(v, start+len(k)+1); err != nil {
				return nil, err
			}
		}
		if key == "" {
			return nil, errors.New("empty key")
		}
		res[key] = val
	}
	return res, nil
}
