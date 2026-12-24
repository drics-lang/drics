package main

import (
	"errors"
	"fmt"
	"os"
	"strings"
	"unicode"
)

func include_target(line string) *string {
	if !strings.HasPrefix(line, "#include ") {
		return nil
	}
	t := strings.Trim(line[len("#include "):], " \t")
	if t == "" || strings.IndexFunc(t, unicode.IsSpace) >= 0 {
		return nil
	}
	return &t
}

func baseName(p string) string { return p[strings.LastIndex(p, "/")+1:] }

func splitLines(s string) []string {
	if s == "" {
		return nil
	}
	return strings.Split(strings.TrimSuffix(s, "\n"), "\n")
}

func expandText(path, text string, chain []string, out *strings.Builder) error {
	dir := path[:strings.LastIndex(path, "/")+1]
	for i, line := range splitLines(text) {
		t := include_target(line)
		if t == nil {
			out.WriteString(line + "\n")
			continue
		}
		target := dir + *t
		for _, c := range chain {
			if c == target {
				names := []string{}
				for _, p := range chain {
					names = append(names, baseName(p))
				}
				return errors.New("include cycle: " + strings.Join(append(names, baseName(target)), " -> "))
			}
		}
		data, err := os.ReadFile(target)
		if err != nil {
			return fmt.Errorf("%s line %d: cannot include %s", baseName(path), i+1, *t)
		}
		if err := expandText(target, string(data), append(chain[:len(chain):len(chain)], target), out); err != nil {
			return err
		}
	}
	return nil
}

func expand(path string) (string, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return "", errors.New("cannot read " + baseName(path))
	}
	var out strings.Builder
	if err := expandText(path, string(data), []string{path}, &out); err != nil {
		return "", err
	}
	return out.String(), nil
}
