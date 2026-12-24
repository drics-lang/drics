package main

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

type ent struct {
	rel  string
	size int64
}

func main() {
	args := os.Args[1:]
	root := args[0]
	ext := ""
	hasExt := false
	if len(args) == 3 && args[1] == "--ext" {
		ext, hasExt = args[2], true
	}
	st, err := os.Stat(root)
	if err != nil || !st.IsDir() {
		fmt.Fprintln(os.Stderr, "not a directory:", root)
		os.Exit(1)
	}
	var found []ent
	var walk func(d, rel string) error
	walk = func(d, rel string) error {
		es, err := os.ReadDir(d)
		if err != nil {
			return err
		}
		for _, e := range es {
			n := e.Name()
			if strings.HasPrefix(n, ".") {
				continue
			}
			p := filepath.Join(d, n)
			r := n
			if rel != "" {
				r = rel + "/" + n
			}
			fi, err := os.Lstat(p)
			if err != nil {
				continue
			}
			m := fi.Mode()
			if m&os.ModeSymlink != 0 {
				continue
			}
			if m.IsDir() {
				walk(p, r)
			} else if m.IsRegular() && (!hasExt || strings.HasSuffix(n, ext)) {
				found = append(found, ent{r, fi.Size()})
			}
		}
		return nil
	}
	if err := walk(root, ""); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	sort.Slice(found, func(i, j int) bool { return found[i].rel < found[j].rel })
	var total int64
	var sb strings.Builder
	for _, f := range found {
		fmt.Fprintf(&sb, "%s\t%d\n", f.rel, f.size)
		total += f.size
	}
	fmt.Fprintf(&sb, "total: %d files, %d bytes\n", len(found), total)
	fmt.Print(sb.String())
}
