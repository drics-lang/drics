package main

import (
	"fmt"
	"strconv"
	"strings"
)

type Member struct {
	key   string
	value Json
}

type Json interface{ isJson() }

type Null struct{}

type Bool struct{ value bool }

type Num struct{ value int }

type Text struct{ value string }

type Arr struct{ items []Json }

type Obj struct{ members []Member }

func (Null) isJson() {}
func (Bool) isJson() {}
func (Num) isJson()  {}
func (Text) isJson() {}
func (Arr) isJson()  {}
func (Obj) isJson()  {}

func quote(s string, b *strings.Builder) {
	b.WriteByte('"')
	for _, c := range s {
		switch {
		case c == '"':
			b.WriteString("\\\"")
		case c == '\\':
			b.WriteString("\\\\")
		case c == '\n':
			b.WriteString("\\n")
		case c == '\t':
			b.WriteString("\\t")
		case c < 32:
			fmt.Fprintf(b, "\\u%04x", c)
		default:
			b.WriteRune(c)
		}
	}
	b.WriteByte('"')
}

func write(j Json, d int, b *strings.Builder) {
	inner := strings.Repeat("  ", d+1)
	switch x := j.(type) {
	case Null:
		b.WriteString("null")
	case Bool:
		b.WriteString(strconv.FormatBool(x.value))
	case Num:
		b.WriteString(strconv.Itoa(x.value))
	case Text:
		quote(x.value, b)
	case Arr:
		if len(x.items) == 0 {
			b.WriteString("[]")
			return
		}
		b.WriteString("[\n")
		for i, it := range x.items {
			if i > 0 {
				b.WriteString(",\n")
			}
			b.WriteString(inner)
			write(it, d+1, b)
		}
		b.WriteString("\n" + strings.Repeat("  ", d) + "]")
	case Obj:
		if len(x.members) == 0 {
			b.WriteString("{}")
			return
		}
		b.WriteString("{\n")
		for i, m := range x.members {
			if i > 0 {
				b.WriteString(",\n")
			}
			b.WriteString(inner)
			quote(m.key, b)
			b.WriteString(": ")
			write(m.value, d+1, b)
		}
		b.WriteString("\n" + strings.Repeat("  ", d) + "}")
	}
}

func pretty(j Json) string {
	var b strings.Builder
	write(j, 0, &b)
	return b.String()
}
