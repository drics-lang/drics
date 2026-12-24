package main

import (
	"encoding/json"
	"fmt"
	"os"
	"regexp"
	"strconv"
	"strings"
)

type Opts struct {
	Dest    string   `json:"dest"`
	Keep    *int64   `json:"keep"`
	Label   *string  `json:"label"`
	DryRun  bool     `json:"dry_run"`
	Verbose bool     `json:"verbose"`
	Sources []string `json:"sources"`
}

func usage(msg string) {
	fmt.Fprintln(os.Stderr, msg)
	os.Exit(2)
}

func main() {
	args := os.Args[1:]
	o := Opts{Sources: []string{}}
	var pos []string
	for i := 0; i < len(args); i++ {
		a := args[i]
		if !strings.HasPrefix(a, "--") {
			pos = append(pos, a)
			continue
		}
		name, val, eq := a, "", false
		if j := strings.Index(a, "="); j >= 0 {
			name, val, eq = a[:j], a[j+1:], true
		}
		switch {
		case (name == "--dry-run" || name == "--verbose") && !eq:
			if name == "--dry-run" {
				o.DryRun = true
			} else {
				o.Verbose = true
			}
		case name == "--keep" || name == "--label":
			if !eq {
				if i+1 >= len(args) {
					usage(name + " needs a value")
				}
				i++
				val = args[i]
			}
			if name == "--keep" {
				if !regexp.MustCompile(`^-?[0-9]+$`).MatchString(val) {
					usage("--keep: not an integer: " + val)
				}
				n, err := strconv.ParseInt(val, 10, 64)
				if err != nil {
					usage("--keep: not an integer: " + val)
				}
				o.Keep = &n
			} else {
				v := val
				o.Label = &v
			}
		default:
			usage("unknown flag " + name + "; known flags: --keep, --label, --dry-run, --verbose")
		}
	}
	if len(pos) == 0 {
		usage("missing argument: dest")
	}
	o.Dest = pos[0]
	o.Sources = append(o.Sources, pos[1:]...)
	b, _ := json.Marshal(o)
	fmt.Println(string(b))
}
