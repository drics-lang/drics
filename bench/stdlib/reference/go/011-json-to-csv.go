package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"strconv"
	"strings"
)

type kv struct {
	k string
	v string
}

func fail(msg string) {
	fmt.Fprintln(os.Stderr, msg)
	os.Exit(1)
}

func cell(tok json.Token) (string, bool) {
	switch v := tok.(type) {
	case nil:
		return "", true
	case bool:
		if v {
			return "true", true
		}
		return "false", true
	case json.Number:
		s := v.String()
		if !strings.ContainsAny(s, ".eE") {
			return s, true
		}
		f, _ := strconv.ParseFloat(s, 64)
		return strconv.FormatFloat(f, 'f', -1, 64), true
	case string:
		if strings.ContainsAny(v, ",\"\r\n") || strings.HasPrefix(v, " ") || strings.HasSuffix(v, " ") {
			return "\"" + strings.ReplaceAll(v, "\"", "\"\"") + "\"", true
		}
		return v, true
	}
	return "", false
}

func quote(s string) string {
	c, _ := cell(s)
	return c
}

func main() {
	src, dst := os.Args[1], os.Args[2]
	data, err := os.ReadFile(src)
	if err != nil {
		fail(err.Error())
	}
	if !json.Valid(data) {
		fail("invalid JSON")
	}
	d := json.NewDecoder(bytes.NewReader(data))
	d.UseNumber()
	tok, _ := d.Token()
	if dl, ok := tok.(json.Delim); !ok || dl != '[' {
		fail("not an array of objects")
	}
	var rows [][]kv
	var cols []string
	seen := map[string]bool{}
	for d.More() {
		tok, _ := d.Token()
		if dl, ok := tok.(json.Delim); !ok || dl != '{' {
			fail("not an array of objects")
		}
		var row []kv
		for d.More() {
			kt, _ := d.Token()
			k := kt.(string)
			vt, _ := d.Token()
			c, ok := cell(vt)
			if !ok {
				fail(fmt.Sprintf("row %d: %s is not a scalar", len(rows)+1, k))
			}
			row = append(row, kv{k, c})
			if !seen[k] {
				seen[k] = true
				cols = append(cols, k)
			}
		}
		d.Token()
		rows = append(rows, row)
	}
	var sb strings.Builder
	if len(rows) > 0 {
		var hs []string
		for _, c := range cols {
			hs = append(hs, quote(c))
		}
		sb.WriteString(strings.Join(hs, ",") + "\n")
		for _, r := range rows {
			m := map[string]string{}
			for _, p := range r {
				m[p.k] = p.v
			}
			var cs []string
			for _, c := range cols {
				cs = append(cs, m[c])
			}
			sb.WriteString(strings.Join(cs, ",") + "\n")
		}
	}
	if err := os.WriteFile(dst, []byte(sb.String()), 0o644); err != nil {
		fail(err.Error())
	}
	fmt.Printf("wrote %d rows, %d columns\n", len(rows), len(cols))
}
