package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"regexp"
	"strings"
)

func fail(msg string) {
	fmt.Fprintln(os.Stderr, msg)
	os.Exit(1)
}

func lookup(vars map[string]interface{}, path string) string {
	var v interface{} = vars
	for _, k := range strings.Split(path, ".") {
		m, ok := v.(map[string]interface{})
		if !ok {
			fail("missing variable: " + path)
		}
		v, ok = m[k]
		if !ok {
			fail("missing variable: " + path)
		}
	}
	switch x := v.(type) {
	case nil:
		return ""
	case bool:
		if x {
			return "true"
		}
		return "false"
	case string:
		return x
	case json.Number:
		if !strings.ContainsAny(x.String(), ".eE") {
			return x.String()
		}
	}
	fail("not printable: " + path)
	return ""
}

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		fail(err.Error())
	}
	d := json.NewDecoder(bytes.NewReader(data))
	d.UseNumber()
	var vars map[string]interface{}
	if err := d.Decode(&vars); err != nil || vars == nil {
		fail("vars: not a JSON object")
	}
	in, _ := io.ReadAll(os.Stdin)
	tpl := string(in)
	re := regexp.MustCompile(`^\{\{ *([A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)*)((?: *\| *[A-Za-z0-9_]+)*) *\}\}`)
	var out strings.Builder
	i := 0
	for {
		j := strings.Index(tpl[i:], "{{")
		if j < 0 {
			out.WriteString(tpl[i:])
			break
		}
		j += i
		out.WriteString(tpl[i:j])
		m := re.FindStringSubmatchIndex(tpl[j:])
		if m == nil {
			fail(fmt.Sprintf("bad placeholder at line %d", strings.Count(tpl[:j], "\n")+1))
		}
		path := tpl[j+m[2] : j+m[3]]
		filters := tpl[j+m[4] : j+m[5]]
		v := lookup(vars, path)
		parts := strings.Split(filters, "|")
		for _, f := range parts[1:] {
			switch strings.TrimSpace(f) {
			case "upper":
				v = strings.ToUpper(v)
			case "lower":
				v = strings.ToLower(v)
			case "trim":
				v = strings.Trim(v, " \t\r\n")
			default:
				fail("unknown filter: " + strings.TrimSpace(f))
			}
		}
		out.WriteString(v)
		i = j + m[1]
	}
	os.Stdout.WriteString(out.String())
}
