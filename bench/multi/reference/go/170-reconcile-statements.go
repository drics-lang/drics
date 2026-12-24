package main

import (
	"fmt"
	"os"
	"sort"
	"strings"
)

type Report struct {
	matched        int
	mismatched     []string
	only_in_bank   []string
	only_in_ledger []string
	difference     int
}

func digitsLen(s string, lo, hi int) bool {
	if len(s) < lo || len(s) > hi {
		return false
	}
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return false
		}
	}
	return true
}

func parse_amount(text string) (int, error) {
	neg := strings.HasPrefix(text, "-")
	t := strings.TrimPrefix(text, "-")
	whole, frac, ok := strings.Cut(t, ".")
	if !ok || !digitsLen(whole, 1, 10) || !digitsLen(frac, 2, 2) {
		return 0, fmt.Errorf("bad amount %s", text)
	}
	v := 0
	for i := 0; i < len(whole); i++ {
		v = v*10 + int(whole[i]-'0')
	}
	v = v*100 + int(frac[0]-'0')*10 + int(frac[1]-'0')
	if neg {
		v = -v
	}
	return v, nil
}

func format_cents(cents int) string {
	sign := ""
	if cents < 0 {
		sign, cents = "-", -cents
	}
	return fmt.Sprintf("%s%d.%02d", sign, cents/100, cents%100)
}

type record struct {
	date  string
	cents int
}

func loadCSV(path string) (map[string]record, int, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, 0, fmt.Errorf("cannot read %s", path)
	}
	lines := strings.Split(string(data), "\n")
	if lines[0] != "id,date,amount" {
		return nil, 0, fmt.Errorf("%s:1: bad header", path)
	}
	recs := map[string]record{}
	total := 0
	for i := 1; i < len(lines); i++ {
		ln, n := lines[i], i+1
		if ln == "" {
			continue
		}
		f := strings.Split(ln, ",")
		if len(f) != 3 {
			return nil, 0, fmt.Errorf("%s:%d: expected 3 fields", path, n)
		}
		id, date, amt := f[0], f[1], f[2]
		if id == "" {
			return nil, 0, fmt.Errorf("%s:%d: empty id", path, n)
		}
		if len(date) != 10 || date[4] != '-' || date[7] != '-' || !digitsLen(date[:4]+date[5:7]+date[8:], 8, 8) {
			return nil, 0, fmt.Errorf("%s:%d: bad date %s", path, n, date)
		}
		c, err := parse_amount(amt)
		if err != nil {
			return nil, 0, fmt.Errorf("%s:%d: bad amount %s", path, n, amt)
		}
		if _, dup := recs[id]; dup {
			return nil, 0, fmt.Errorf("%s:%d: duplicate id %s", path, n, id)
		}
		recs[id] = record{date, c}
		total += c
	}
	return recs, total, nil
}

func reconcile(bank_path string, ledger_path string) (Report, error) {
	bank, bt, err := loadCSV(bank_path)
	if err != nil {
		return Report{}, err
	}
	ledger, lt, err := loadCSV(ledger_path)
	if err != nil {
		return Report{}, err
	}
	ids := []string{}
	for id := range bank {
		ids = append(ids, id)
	}
	for id := range ledger {
		if _, ok := bank[id]; !ok {
			ids = append(ids, id)
		}
	}
	sort.Strings(ids)
	rep := Report{mismatched: []string{}, only_in_bank: []string{}, only_in_ledger: []string{}, difference: bt - lt}
	for _, id := range ids {
		b, inB := bank[id]
		l, inL := ledger[id]
		switch {
		case inB && inL && b == l:
			rep.matched++
		case inB && inL:
			rep.mismatched = append(rep.mismatched, fmt.Sprintf("%s: bank %s %s, ledger %s %s", id, b.date, format_cents(b.cents), l.date, format_cents(l.cents)))
		case inB:
			rep.only_in_bank = append(rep.only_in_bank, fmt.Sprintf("%s %s %s", id, b.date, format_cents(b.cents)))
		default:
			rep.only_in_ledger = append(rep.only_in_ledger, fmt.Sprintf("%s %s %s", id, l.date, format_cents(l.cents)))
		}
	}
	return rep, nil
}
