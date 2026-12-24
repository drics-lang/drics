package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

func fold(s string, on bool) string {
	if !on {
		return s
	}
	b := []byte(s)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 32
		}
	}
	return string(b)
}

func main() {
	args := os.Args[1:]
	opts := map[string]bool{}
	i := 0
	for i < len(args) && (args[i] == "-i" || args[i] == "-n" || args[i] == "-v" || args[i] == "-c") {
		opts[args[i]] = true
		i++
	}
	if i < len(args) && strings.HasPrefix(args[i], "-") && len(args[i]) > 1 {
		fmt.Fprintln(os.Stderr, "grep: unknown option", args[i])
		os.Exit(2)
	}
	rest := args[i:]
	if len(rest) < 2 {
		fmt.Fprintln(os.Stderr, "usage: grep [-i] [-n] [-v] [-c] PATTERN FILE...")
		os.Exit(2)
	}
	pat := fold(rest[0], opts["-i"])
	files := rest[1:]
	multi := len(files) > 1
	out := bufio.NewWriter(os.Stdout)
	selected, bad := 0, false
	for _, name := range files {
		data, err := os.ReadFile(name)
		if err != nil {
			fmt.Fprintf(os.Stderr, "grep: %s: cannot read\n", name)
			bad = true
			continue
		}
		text := string(data)
		var lines []string
		if text != "" {
			lines = strings.Split(strings.TrimSuffix(text, "\n"), "\n")
			if text == "\n" {
				lines = []string{""}
			}
		}
		count := 0
		for n, line := range lines {
			hit := strings.Contains(fold(line, opts["-i"]), pat)
			if hit != opts["-v"] {
				count++
				if !opts["-c"] {
					if multi {
						out.WriteString(name + ":")
					}
					if opts["-n"] {
						fmt.Fprintf(out, "%d:", n+1)
					}
					out.WriteString(line + "\n")
				}
			}
		}
		if opts["-c"] {
			if multi {
				out.WriteString(name + ":")
			}
			fmt.Fprintf(out, "%d\n", count)
		}
		selected += count
	}
	out.Flush()
	if bad {
		os.Exit(2)
	}
	if selected == 0 {
		os.Exit(1)
	}
}
