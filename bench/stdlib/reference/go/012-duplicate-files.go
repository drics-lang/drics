package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

type group struct {
	hash  string
	size  int
	paths []string
}

func main() {
	root := os.Args[1]
	st, err := os.Stat(root)
	if err != nil || !st.IsDir() {
		fmt.Fprintln(os.Stderr, "not a directory:", root)
		os.Exit(1)
	}
	groups := map[string]*group{}
	var walk func(d, rel string) error
	walk = func(d, rel string) error {
		es, err := os.ReadDir(d)
		if err != nil {
			return err
		}
		for _, e := range es {
			p := filepath.Join(d, e.Name())
			r := e.Name()
			if rel != "" {
				r = rel + "/" + r
			}
			fi, err := os.Lstat(p)
			if err != nil {
				return err
			}
			if fi.Mode()&os.ModeSymlink != 0 {
				continue
			}
			if fi.IsDir() {
				if err := walk(p, r); err != nil {
					return err
				}
			} else if fi.Mode().IsRegular() && fi.Size() > 0 {
				data, err := os.ReadFile(p)
				if err != nil {
					return err
				}
				h := sha256.Sum256(data)
				k := hex.EncodeToString(h[:])
				g := groups[k]
				if g == nil {
					g = &group{hash: k, size: len(data)}
					groups[k] = g
				}
				g.paths = append(g.paths, r)
			}
		}
		return nil
	}
	if err := walk(root, ""); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	var gs []*group
	for _, g := range groups {
		if len(g.paths) > 1 {
			sort.Strings(g.paths)
			gs = append(gs, g)
		}
	}
	sort.Slice(gs, func(i, j int) bool { return gs[i].paths[0] < gs[j].paths[0] })
	var sb strings.Builder
	wasted := 0
	for _, g := range gs {
		fmt.Fprintf(&sb, "%s %d: %s\n", g.hash[:12], g.size, strings.Join(g.paths, ", "))
		wasted += g.size * (len(g.paths) - 1)
	}
	fmt.Fprintf(&sb, "groups: %d, wasted: %d bytes\n", len(gs), wasted)
	fmt.Print(sb.String())
}
