package main

import (
	"errors"
	"fmt"
	"strconv"
	"strings"
)

const rpnBound = 1_000_000_000_000_000

var errRpnSyntax = errors.New("syntax error")

func rpnDigit(c rune) bool { return c >= '0' && c <= '9' }
func rpnLower(c rune) bool { return c >= 'a' && c <= 'z' }

func rpnLex(src string) ([]string, error) {
	cs := []rune(src)
	for k, c := range cs {
		if !(c == ' ' || rpnDigit(c) || rpnLower(c) || strings.ContainsRune("+-*/^(),", c)) {
			return nil, fmt.Errorf("bad character at %d", k)
		}
	}
	var toks []string
	i := 0
	for i < len(cs) {
		c := cs[i]
		switch {
		case c == ' ':
			i++
		case rpnDigit(c) || rpnLower(c):
			test := rpnLower
			if rpnDigit(c) {
				test = rpnDigit
			}
			j := i
			for j < len(cs) && test(cs[j]) {
				j++
			}
			toks = append(toks, string(cs[i:j]))
			i = j
		default:
			toks = append(toks, string(c))
			i++
		}
	}
	return toks, nil
}

func rpnKnown(name string) bool {
	switch name {
	case "abs", "max", "min", "gcd", "clamp":
		return true
	}
	return false
}

func rpnArityOk(name string, k int) bool {
	switch name {
	case "abs":
		return k == 1
	case "gcd":
		return k == 2
	case "clamp":
		return k == 3
	}
	return k >= 1
}

func rpnStripZeros(t string) string {
	s := strings.TrimLeft(t, "0")
	if s == "" {
		return "0"
	}
	return s
}

type rpnParser struct {
	t   []string
	pos int
	out []string
}

func (p *rpnParser) peek() string {
	if p.pos < len(p.t) {
		return p.t[p.pos]
	}
	return ""
}

func (p *rpnParser) expr() error {
	if err := p.term(); err != nil {
		return err
	}
	for p.peek() == "+" || p.peek() == "-" {
		op := p.peek()
		p.pos++
		if err := p.term(); err != nil {
			return err
		}
		p.out = append(p.out, op)
	}
	return nil
}

func (p *rpnParser) term() error {
	if err := p.unary(); err != nil {
		return err
	}
	for p.peek() == "*" || p.peek() == "/" {
		op := p.peek()
		p.pos++
		if err := p.unary(); err != nil {
			return err
		}
		p.out = append(p.out, op)
	}
	return nil
}

func (p *rpnParser) unary() error {
	if p.peek() == "-" {
		p.pos++
		if err := p.unary(); err != nil {
			return err
		}
		p.out = append(p.out, "neg")
		return nil
	}
	return p.power()
}

func (p *rpnParser) power() error {
	if err := p.atom(); err != nil {
		return err
	}
	if p.peek() == "^" {
		p.pos++
		if err := p.unary(); err != nil {
			return err
		}
		p.out = append(p.out, "^")
	}
	return nil
}

func (p *rpnParser) atom() error {
	tok := p.peek()
	if tok == "" {
		return errRpnSyntax
	}
	c := rune(tok[0])
	switch {
	case rpnDigit(c):
		p.pos++
		p.out = append(p.out, rpnStripZeros(tok))
	case rpnLower(c):
		if !rpnKnown(tok) {
			return fmt.Errorf("unknown function %s", tok)
		}
		p.pos++
		if p.peek() != "(" {
			return errRpnSyntax
		}
		p.pos++
		k := 0
		if p.peek() == ")" {
			p.pos++
		} else {
			for {
				if err := p.expr(); err != nil {
					return err
				}
				k++
				if p.peek() == "," {
					p.pos++
				} else if p.peek() == ")" {
					p.pos++
					break
				} else {
					return errRpnSyntax
				}
			}
		}
		if !rpnArityOk(tok, k) {
			return fmt.Errorf("wrong arity for %s", tok)
		}
		p.out = append(p.out, fmt.Sprintf("%s/%d", tok, k))
	case tok == "(":
		p.pos++
		if err := p.expr(); err != nil {
			return err
		}
		if p.peek() != ")" {
			return errRpnSyntax
		}
		p.pos++
	default:
		return errRpnSyntax
	}
	return nil
}

func to_rpn(src string) ([]string, error) {
	t, err := rpnLex(src)
	if err != nil {
		return nil, err
	}
	p := &rpnParser{t: t, out: []string{}}
	if err := p.expr(); err != nil {
		return nil, err
	}
	if p.pos != len(p.t) {
		return nil, errRpnSyntax
	}
	return p.out, nil
}

func rpnAllDigits(s string) bool {
	if s == "" {
		return false
	}
	for _, c := range s {
		if !rpnDigit(c) {
			return false
		}
	}
	return true
}

func rpnAbs(v int) int {
	if v < 0 {
		return -v
	}
	return v
}

var errOverflow = errors.New("overflow")

func rpnMul(a, b int) (int, error) {
	if a != 0 && rpnAbs(b) > rpnBound/rpnAbs(a) {
		return 0, errOverflow
	}
	return a * b, nil
}

func rpnPow(a, b int) (int, error) {
	if b < 0 {
		return 0, errors.New("negative exponent")
	}
	if b == 0 {
		return 1, nil
	}
	if a == 0 || a == 1 {
		return a, nil
	}
	if a == -1 {
		if b%2 == 0 {
			return 1, nil
		}
		return -1, nil
	}
	r := 1
	for i := 0; i < b; i++ {
		var err error
		if r, err = rpnMul(r, a); err != nil {
			return 0, err
		}
	}
	return r, nil
}

func rpnGcd(x, y int) int {
	a, b := rpnAbs(x), rpnAbs(y)
	for b != 0 {
		a, b = b, a%b
	}
	return a
}

func eval_rpn(tokens []string) (int, error) {
	var st []int
	under := errors.New("stack underflow")
	for _, t := range tokens {
		body := strings.TrimPrefix(t, "-")
		switch {
		case rpnAllDigits(body):
			d := rpnStripZeros(body)
			v := rpnBound + 1
			if len(d) <= 16 {
				v, _ = strconv.Atoi(d)
			}
			if body != t {
				v = -v
			}
			if rpnAbs(v) > rpnBound {
				return 0, errOverflow
			}
			st = append(st, v)
		case t == "+" || t == "-" || t == "*" || t == "/" || t == "^":
			if len(st) < 2 {
				return 0, under
			}
			a, b := st[len(st)-2], st[len(st)-1]
			st = st[:len(st)-2]
			var r int
			var err error
			switch t {
			case "+":
				r = a + b
			case "-":
				r = a - b
			case "*":
				r, err = rpnMul(a, b)
			case "/":
				if b == 0 {
					return 0, errors.New("division by zero")
				}
				r = a / b
			default:
				r, err = rpnPow(a, b)
			}
			if err != nil {
				return 0, err
			}
			if rpnAbs(r) > rpnBound {
				return 0, errOverflow
			}
			st = append(st, r)
		case t == "neg":
			if len(st) < 1 {
				return 0, under
			}
			st[len(st)-1] = -st[len(st)-1]
		default:
			name, ks, ok := strings.Cut(t, "/")
			if !ok || !rpnKnown(name) || !rpnAllDigits(ks) {
				return 0, fmt.Errorf("bad token %s", t)
			}
			kd := rpnStripZeros(ks)
			k := 1_000_000_000
			if len(kd) <= 9 {
				k, _ = strconv.Atoi(kd)
			}
			if !rpnArityOk(name, k) {
				return 0, fmt.Errorf("wrong arity for %s", name)
			}
			if len(st) < k {
				return 0, under
			}
			vals := append([]int(nil), st[len(st)-k:]...)
			st = st[:len(st)-k]
			var r int
			switch name {
			case "abs":
				r = rpnAbs(vals[0])
			case "max":
				r = vals[0]
				for _, v := range vals {
					if v > r {
						r = v
					}
				}
			case "min":
				r = vals[0]
				for _, v := range vals {
					if v < r {
						r = v
					}
				}
			case "gcd":
				r = rpnGcd(vals[0], vals[1])
			default:
				r = min(max(vals[0], vals[1]), vals[2])
			}
			st = append(st, r)
		}
	}
	if len(st) != 1 {
		return 0, fmt.Errorf("stack has %d values", len(st))
	}
	return st[0], nil
}

func calc(src string) (int, error) {
	t, err := to_rpn(src)
	if err != nil {
		return 0, err
	}
	return eval_rpn(t)
}
