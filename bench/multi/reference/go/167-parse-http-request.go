package main

import (
	"errors"
	"sort"
	"strconv"
	"strings"
)

type Pair struct {
	name  string
	value string
}

type Request struct {
	method  string
	path    string
	query   []Pair
	version string
	headers []Pair
	body    string
}

func hexVal(c byte) int {
	switch {
	case c >= '0' && c <= '9':
		return int(c - '0')
	case c >= 'a' && c <= 'f':
		return int(c-'a') + 10
	case c >= 'A' && c <= 'F':
		return int(c-'A') + 10
	}
	return -1
}

func decodeQuery(s string) (string, error) {
	var sb strings.Builder
	for i := 0; i < len(s); i++ {
		c := s[i]
		switch c {
		case '+':
			sb.WriteByte(' ')
		case '%':
			if i+2 >= len(s) || hexVal(s[i+1]) < 0 || hexVal(s[i+2]) < 0 {
				return "", errors.New("bad escape in query")
			}
			code := hexVal(s[i+1])*16 + hexVal(s[i+2])
			if code < 32 || code > 126 {
				return "", errors.New("bad escape in query")
			}
			sb.WriteByte(byte(code))
			i += 2
		default:
			sb.WriteByte(c)
		}
	}
	return sb.String(), nil
}

func parse_query(query string) (map[string]string, error) {
	out := map[string]string{}
	for _, piece := range strings.Split(query, "&") {
		if piece == "" {
			continue
		}
		k, v, _ := strings.Cut(piece, "=")
		k, err := decodeQuery(k)
		if err != nil {
			return nil, err
		}
		v, err = decodeQuery(v)
		if err != nil {
			return nil, err
		}
		if k == "" {
			return nil, errors.New("empty key in query")
		}
		out[k] = v
	}
	return out, nil
}

func sortedPairs(m map[string]string) []Pair {
	out := []Pair{}
	for k, v := range m {
		out = append(out, Pair{k, v})
	}
	sort.Slice(out, func(i, j int) bool { return out[i].name < out[j].name })
	return out
}

func validHeaderName(n string) bool {
	if n == "" {
		return false
	}
	for i := 0; i < len(n); i++ {
		c := n[i]
		if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || c == '-') {
			return false
		}
	}
	return true
}

func parse_request(text string) (Request, error) {
	head, body, found := strings.Cut(text, "\r\n\r\n")
	if !found {
		return Request{}, errors.New("incomplete headers")
	}
	lines := strings.Split(head, "\r\n")
	parts := strings.Split(lines[0], " ")
	if len(parts) != 3 || parts[0] == "" || parts[1] == "" || parts[2] == "" {
		return Request{}, errors.New("bad request line")
	}
	method, target, version := parts[0], parts[1], parts[2]
	for i := 0; i < len(method); i++ {
		if method[i] < 'A' || method[i] > 'Z' {
			return Request{}, errors.New("bad method")
		}
	}
	if !strings.HasPrefix(target, "/") {
		return Request{}, errors.New("bad target")
	}
	path, qs, hasQ := strings.Cut(target, "?")
	query := map[string]string{}
	if hasQ {
		q, err := parse_query(qs)
		if err != nil {
			return Request{}, err
		}
		query = q
	}
	if version != "HTTP/1.0" && version != "HTTP/1.1" {
		return Request{}, errors.New("bad version")
	}
	headers := map[string]string{}
	for i, ln := range lines[1:] {
		name, val, ok := strings.Cut(ln, ":")
		if !ok || !validHeaderName(name) {
			return Request{}, errors.New("bad header at line " + strconv.Itoa(i+2))
		}
		key := strings.ToLower(name)
		val = strings.Trim(val, " \t")
		if old, had := headers[key]; had {
			headers[key] = old + ", " + val
		} else {
			headers[key] = val
		}
	}
	if _, ok := headers["host"]; version == "HTTP/1.1" && !ok {
		return Request{}, errors.New("missing host")
	}
	if cl, ok := headers["content-length"]; ok {
		good := len(cl) >= 1 && len(cl) <= 9
		for i := 0; good && i < len(cl); i++ {
			good = cl[i] >= '0' && cl[i] <= '9'
		}
		if !good {
			return Request{}, errors.New("bad content-length")
		}
		n, _ := strconv.Atoi(cl)
		if len(body) < n {
			return Request{}, errors.New("body too short")
		}
		if len(body) > n {
			return Request{}, errors.New("body too long")
		}
	} else if body != "" {
		return Request{}, errors.New("body without content-length")
	}
	return Request{method, path, sortedPairs(query), version, sortedPairs(headers), body}, nil
}
