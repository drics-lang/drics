package main

import (
	"errors"
	"fmt"
	"strings"
)

type Rgb struct {
	r int
	g int
	b int
}

func parse_hex_color(s string) (Rgb, error) {
	t := strings.Trim(s, " ")
	if !strings.HasPrefix(t, "#") {
		return Rgb{}, errors.New("missing #")
	}
	cs := []rune(t[1:])
	if len(cs) != 3 && len(cs) != 6 {
		return Rgb{}, errors.New("bad length")
	}
	v := []int{}
	for _, c := range cs {
		k := strings.IndexRune("0123456789abcdef", c|0x20)
		if c > 127 || k < 0 || (c >= 'g' && c <= 'z') {
			return Rgb{}, fmt.Errorf("bad digit %c", c)
		}
		v = append(v, k)
	}
	if len(v) == 3 {
		return Rgb{v[0] * 17, v[1] * 17, v[2] * 17}, nil
	}
	return Rgb{v[0]*16 + v[1], v[2]*16 + v[3], v[4]*16 + v[5]}, nil
}
