package main

import "fmt"

type ratom struct {
	kind   byte // '.', 'c' (one character) or '['
	ch     rune
	neg    bool
	lo, hi []rune
	quant  rune // 0, '*', '+' or '?'
}

func (a *ratom) hit(c rune) bool {
	switch a.kind {
	case '.':
		return true
	case 'c':
		return c == a.ch
	}
	in := false
	for k := range a.lo {
		if a.lo[k] <= c && c <= a.hi[k] {
			in = true
		}
	}
	return in != a.neg
}

func parsePattern(p []rune) ([]*ratom, error) {
	atoms := []*ratom{}
	lastQuant := false
	for i := 0; i < len(p); {
		c := p[i]
		if c == '*' || c == '+' || c == '?' {
			if len(atoms) == 0 || lastQuant {
				return nil, fmt.Errorf("bad pattern: nothing to repeat at %d", i)
			}
			atoms[len(atoms)-1].quant = c
			lastQuant = true
			i++
			continue
		}
		lastQuant = false
		switch c {
		case '.':
			atoms = append(atoms, &ratom{kind: '.'})
			i++
		case '\\':
			if i+1 >= len(p) {
				return nil, fmt.Errorf("bad pattern: trailing \\ at %d", i)
			}
			atoms = append(atoms, &ratom{kind: 'c', ch: p[i+1]})
			i += 2
		case '[':
			start := i
			a := &ratom{kind: '['}
			i++
			if i < len(p) && p[i] == '^' {
				a.neg = true
				i++
			}
			member := func() (rune, error) {
				if p[i] == '\\' {
					if i+1 >= len(p) {
						return 0, fmt.Errorf("bad pattern: trailing \\ at %d", i)
					}
					i += 2
					return p[i-1], nil
				}
				i++
				return p[i-1], nil
			}
			for {
				if i >= len(p) {
					return nil, fmt.Errorf("bad pattern: unclosed [ at %d", start)
				}
				if p[i] == ']' {
					break
				}
				mpos := i
				lo, err := member()
				if err != nil {
					return nil, err
				}
				hi := lo
				if i+1 < len(p) && p[i] == '-' && p[i+1] != ']' {
					i++
					hi, err = member()
					if err != nil {
						return nil, err
					}
					if hi < lo {
						return nil, fmt.Errorf("bad pattern: bad range at %d", mpos)
					}
				}
				a.lo = append(a.lo, lo)
				a.hi = append(a.hi, hi)
			}
			if len(a.lo) == 0 {
				return nil, fmt.Errorf("bad pattern: empty class at %d", start)
			}
			i++
			atoms = append(atoms, a)
		default:
			atoms = append(atoms, &ratom{kind: 'c', ch: c})
			i++
		}
	}
	return atoms, nil
}

func matches(pattern string, text string) (bool, error) {
	atoms, err := parsePattern([]rune(pattern))
	if err != nil {
		return false, err
	}
	t := []rune(text)
	memo := map[[3]int]bool{}
	// m(k, j, star): can atoms[k:] match t[j:], with atoms[k] read as `*` when star is 1?
	var m func(k, j, star int) bool
	m = func(k, j, star int) bool {
		if k == len(atoms) {
			return j == len(t)
		}
		key := [3]int{k, j, star}
		if v, ok := memo[key]; ok {
			return v
		}
		a := atoms[k]
		q := a.quant
		if star == 1 {
			q = '*'
		}
		one := j < len(t) && a.hit(t[j])
		var r bool
		switch q {
		case 0:
			r = one && m(k+1, j+1, 0)
		case '?':
			r = (one && m(k+1, j+1, 0)) || m(k+1, j, 0)
		case '*':
			r = m(k+1, j, 0) || (one && m(k, j+1, 1))
		case '+':
			r = one && m(k, j+1, 1)
		}
		memo[key] = r
		return r
	}
	return m(0, 0, 0), nil
}
