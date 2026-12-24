package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"os"
	"regexp"
	"strings"
)

func digest(p string) (string, error) {
	d, err := os.ReadFile(p)
	if err != nil {
		return "", err
	}
	h := sha256.Sum256(d)
	return hex.EncodeToString(h[:]), nil
}

func main() {
	args := os.Args[1:]
	if len(args) >= 2 && args[0] == "sum" {
		code := 0
		for _, n := range args[1:] {
			h, err := digest(n)
			if err != nil {
				fmt.Fprintf(os.Stderr, "checksum: %s: cannot read\n", n)
				code = 1
				continue
			}
			fmt.Printf("%s  %s\n", h, n)
		}
		os.Exit(code)
	}
	if len(args) == 2 && args[0] == "check" {
		data, err := os.ReadFile(args[1])
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		re := regexp.MustCompile(`^([0-9A-Fa-f]{64})  (.+)$`)
		ok, failed, missing, bad := 0, 0, 0, 0
		for n, line := range strings.Split(string(data), "\n") {
			line = strings.TrimSuffix(line, "\r")
			if line == "" {
				continue
			}
			m := re.FindStringSubmatch(line)
			if m == nil {
				fmt.Printf("line %d: malformed\n", n+1)
				bad++
				continue
			}
			h, err := digest(m[2])
			res := "OK"
			if err != nil {
				res = "MISSING"
				missing++
			} else if h != strings.ToLower(m[1]) {
				res = "FAILED"
				failed++
			} else {
				ok++
			}
			fmt.Printf("%s: %s\n", m[2], res)
		}
		fmt.Printf("summary: %d OK, %d FAILED, %d MISSING, %d malformed\n", ok, failed, missing, bad)
		if failed+missing+bad > 0 {
			os.Exit(1)
		}
		return
	}
	fmt.Fprintln(os.Stderr, "usage: PROG sum FILE... | PROG check SUMS")
	os.Exit(1)
}
