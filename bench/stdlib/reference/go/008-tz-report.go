package main

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"time"
)

type Doc struct {
	Zones    []string `json:"zones"`
	Meetings []struct {
		Title   string `json:"title"`
		Start   string `json:"start"`
		Minutes int    `json:"minutes"`
	} `json:"meetings"`
}

func civil(t time.Time) time.Time {
	return time.Date(t.Year(), t.Month(), t.Day(), 0, 0, 0, 0, time.UTC)
}

func main() {
	data, err := os.ReadFile(os.Args[1])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	var doc Doc
	if err := json.Unmarshal(data, &doc); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	locs := map[string]*time.Location{}
	for _, z := range doc.Zones {
		l, err := time.LoadLocation(z)
		if err != nil || z == "" || z == "Local" {
			fmt.Fprintln(os.Stderr, "unknown time zone:", z)
			os.Exit(1)
		}
		locs[z] = l
	}
	var sb strings.Builder
	for _, m := range doc.Meetings {
		s, err := time.Parse(time.RFC3339Nano, m.Start)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		e := s.Add(time.Duration(m.Minutes) * time.Minute)
		sb.WriteString(m.Title + "\n")
		for _, z := range doc.Zones {
			ls, le := s.In(locs[z]), e.In(locs[z])
			_, off := ls.Zone()
			mins := off / 60
			sign := "+"
			if mins < 0 {
				sign = "-"
				mins = -mins
			}
			days := int(civil(le).Sub(civil(ls)).Hours() / 24)
			extra := ""
			if days != 0 {
				extra = fmt.Sprintf(" +%dd", days)
			}
			fmt.Fprintf(&sb, "  %s: %s-%s%s (UTC%s%02d:%02d)\n", z, ls.Format("2006-01-02 15:04"), le.Format("15:04"), extra, sign, mins/60, mins%60)
		}
	}
	fmt.Print(sb.String())
}
