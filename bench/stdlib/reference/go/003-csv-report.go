package main

import (
	"fmt"
	"os"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

func parseLine(s string) []string {
	var out []string
	var cur strings.Builder
	i := 0
	for {
		cur.Reset()
		if i < len(s) && s[i] == '"' {
			i++
			for i < len(s) {
				if s[i] == '"' {
					if i+1 < len(s) && s[i+1] == '"' {
						cur.WriteByte('"')
						i += 2
						continue
					}
					i++
					break
				}
				cur.WriteByte(s[i])
				i++
			}
			for i < len(s) && s[i] != ',' {
				cur.WriteByte(s[i])
				i++
			}
		} else {
			for i < len(s) && s[i] != ',' {
				cur.WriteByte(s[i])
				i++
			}
		}
		out = append(out, cur.String())
		if i >= len(s) {
			return out
		}
		i++
	}
}

func q(s string) string {
	if strings.ContainsAny(s, ",\"") {
		return "\"" + strings.ReplaceAll(s, "\"", "\"\"") + "\""
	}
	return s
}

func money(c int64) string { return fmt.Sprintf("%d.%02d", c/100, c%100) }

type agg struct {
	units, rev int64
	prod       map[string]int64
}

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	type row struct {
		n int
		f []string
	}
	var rows []row
	for n, line := range strings.Split(string(data), "\n") {
		line = strings.TrimSuffix(line, "\r")
		if line == "" {
			continue
		}
		rows = append(rows, row{n + 1, parseLine(line)})
	}
	if len(rows) == 0 {
		fmt.Fprintln(os.Stderr, "no header")
		os.Exit(1)
	}
	header := rows[0].f
	ix := map[string]int{}
	for _, name := range []string{"region", "product", "units", "price"} {
		ix[name] = -1
		for i, h := range header {
			if h == name {
				ix[name] = i
				break
			}
		}
		if ix[name] < 0 {
			fmt.Fprintln(os.Stderr, "missing column", name)
			os.Exit(1)
		}
	}
	unitsRe := regexp.MustCompile(`^[0-9]{1,6}$`)
	priceRe := regexp.MustCompile(`^[0-9]+(\.[0-9]{1,2})?$`)
	aggs := map[string]*agg{}
	var tu, tc int64
	for _, r := range rows[1:] {
		f := r.f
		if len(f) != len(header) || !unitsRe.MatchString(f[ix["units"]]) || !priceRe.MatchString(f[ix["price"]]) {
			fmt.Fprintf(os.Stderr, "line %d: bad row\n", r.n)
			continue
		}
		p := f[ix["price"]]
		whole, frac := p, ""
		if i := strings.Index(p, "."); i >= 0 {
			whole, frac = p[:i], p[i+1:]
		}
		w, _ := strconv.ParseInt(whole, 10, 64)
		fr, _ := strconv.ParseInt((frac + "00")[:2], 10, 64)
		cents := w*100 + fr
		u, _ := strconv.ParseInt(f[ix["units"]], 10, 64)
		a := aggs[f[ix["region"]]]
		if a == nil {
			a = &agg{prod: map[string]int64{}}
			aggs[f[ix["region"]]] = a
		}
		a.units += u
		a.rev += u * cents
		a.prod[f[ix["product"]]] += u * cents
		tu += u
		tc += u * cents
	}
	var regions []string
	for r := range aggs {
		regions = append(regions, r)
	}
	sort.Slice(regions, func(i, j int) bool {
		a, b := aggs[regions[i]], aggs[regions[j]]
		if a.rev != b.rev {
			return a.rev > b.rev
		}
		return regions[i] < regions[j]
	})
	var sb strings.Builder
	sb.WriteString("region,units,revenue,top_product\n")
	for _, r := range regions {
		a := aggs[r]
		top, best := "", int64(-1)
		for p, v := range a.prod {
			if v > best || (v == best && p < top) {
				top, best = p, v
			}
		}
		fmt.Fprintf(&sb, "%s,%d,%s,%s\n", q(r), a.units, money(a.rev), q(top))
	}
	fmt.Fprintf(&sb, "TOTAL,%d,%s,\n", tu, money(tc))
	fmt.Print(sb.String())
}
