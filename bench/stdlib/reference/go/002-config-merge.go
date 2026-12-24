package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"sort"
	"strings"
)

func fail(msg string) {
	fmt.Fprintln(os.Stderr, msg)
	os.Exit(1)
}

func decode(data []byte) (interface{}, error) {
	d := json.NewDecoder(bytes.NewReader(data))
	d.UseNumber()
	var v interface{}
	if err := d.Decode(&v); err != nil {
		return nil, err
	}
	var extra interface{}
	if err := d.Decode(&extra); err == nil {
		return nil, fmt.Errorf("trailing data")
	}
	if !json.Valid(data) {
		return nil, fmt.Errorf("invalid JSON")
	}
	return v, nil
}

func load(path string) map[string]interface{} {
	data, err := os.ReadFile(path)
	if err != nil {
		fail(path + ": " + err.Error())
	}
	v, err := decode(data)
	if err != nil {
		fail(path + ": " + err.Error())
	}
	m, ok := v.(map[string]interface{})
	if !ok {
		fail(path + ": not a JSON object")
	}
	return m
}

func merge(a, b interface{}) interface{} {
	am, ok1 := a.(map[string]interface{})
	bm, ok2 := b.(map[string]interface{})
	if !ok1 || !ok2 {
		return b
	}
	out := map[string]interface{}{}
	for k, v := range am {
		out[k] = v
	}
	for k, v := range bm {
		if old, ok := out[k]; ok {
			out[k] = merge(old, v)
		} else {
			out[k] = v
		}
	}
	return out
}

func setPath(obj map[string]interface{}, keys []string, v interface{}) {
	d := obj
	for _, k := range keys[:len(keys)-1] {
		next, ok := d[k].(map[string]interface{})
		if !ok {
			next = map[string]interface{}{}
			d[k] = next
		}
		d = next
	}
	d[keys[len(keys)-1]] = v
}

func parseValue(s string) interface{} {
	if json.Valid([]byte(s)) {
		if v, err := decode([]byte(s)); err == nil {
			return v
		}
	}
	return s
}

func main() {
	args := os.Args[1:]
	if len(args) < 2 {
		fail("usage: PROG DEFAULTS CONFIG [--set KEY=VALUE]...")
	}
	var sets [][2]string
	rest := args[2:]
	for len(rest) > 0 {
		a := rest[0]
		if a != "--set" || len(rest) < 2 {
			fail("bad argument: " + a)
		}
		kv := rest[1]
		rest = rest[2:]
		i := strings.Index(kv, "=")
		if i < 0 {
			fail("bad --set argument (no =): " + kv)
		}
		sets = append(sets, [2]string{kv[:i], kv[i+1:]})
	}
	cfg := merge(load(args[0]), load(args[1])).(map[string]interface{})
	var names []string
	env := map[string]string{}
	for _, e := range os.Environ() {
		i := strings.Index(e, "=")
		if i > 0 && strings.HasPrefix(e[:i], "APP_") {
			names = append(names, e[:i])
			env[e[:i]] = e[i+1:]
		}
	}
	sort.Strings(names)
	for _, n := range names {
		setPath(cfg, strings.Split(strings.ToLower(n[4:]), "__"), parseValue(env[n]))
	}
	for _, kv := range sets {
		setPath(cfg, strings.Split(kv[0], "."), parseValue(kv[1]))
	}
	enc := json.NewEncoder(os.Stdout)
	enc.SetEscapeHTML(false)
	enc.Encode(cfg)
}
