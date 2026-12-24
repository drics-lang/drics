package main

import (
	"strconv"
	"strings"
)

type Value interface{ isValue() }

type Num struct{ n int }

type Text struct{ s string }

type Arr struct{ items []Value }

type Obj struct{ entries map[string]Value }

func (Num) isValue()  {}
func (Text) isValue() {}
func (Arr) isValue()  {}
func (Obj) isValue()  {}

func segIndex(seg string) (int, bool) {
	if seg == "" || (len(seg) > 1 && seg[0] == '0') {
		return 0, false
	}
	for _, c := range seg {
		if c < '0' || c > '9' {
			return 0, false
		}
	}
	n, err := strconv.Atoi(seg)
	return n, err == nil
}

func value_at(v Value, path string) *Value {
	if path == "" {
		return &v
	}
	cur := v
	for _, seg := range strings.Split(path, ".") {
		switch x := cur.(type) {
		case Obj:
			next, ok := x.entries[seg]
			if !ok {
				return nil
			}
			cur = next
		case Arr:
			i, ok := segIndex(seg)
			if !ok || i >= len(x.items) {
				return nil
			}
			cur = x.items[i]
		default:
			return nil
		}
	}
	return &cur
}
