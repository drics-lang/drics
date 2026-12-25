package main

import (
	"fmt"
	"sort"
	"time"
)

type CacheEntry struct {
	key       string
	stored_at int
	ttl       int
}

func fresh_keys(entries []CacheEntry) ([]string, error) {
	now := int(time.Now().UnixMilli())
	for _, e := range entries {
		if e.ttl < 0 {
			return nil, fmt.Errorf("bad ttl for %s", e.key)
		}
		if e.stored_at > now {
			return nil, fmt.Errorf("entry %s from the future", e.key)
		}
	}
	latest := map[string]CacheEntry{}
	for _, e := range entries {
		if old, ok := latest[e.key]; !ok || e.stored_at >= old.stored_at {
			latest[e.key] = e
		}
	}
	out := []string{}
	for k, e := range latest {
		if now < e.stored_at+e.ttl {
			out = append(out, k)
		}
	}
	sort.Strings(out)
	return out, nil
}
