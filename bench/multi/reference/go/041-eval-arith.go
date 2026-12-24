package main

import (
	"errors"
	"fmt"
	"strconv"
)

type atok struct {
	kind byte // 'n' number, else the operator or parenthesis
	val  int
	pos  int
}

type anode struct {
	op          byte // 'n' number, 'u' negation, else a binary operator
	val         int
	left, right *anode
}

type aparser struct {
	toks []atok
	i    int
}

func (p *aparser) need() (atok, error) {
	if p.i >= len(p.toks) {
		return atok{}, errors.New("unexpected end of input")
	}
	return p.toks[p.i], nil
}

func (p *aparser) expr() (*anode, error) {
	l, err := p.term()
	if err != nil {
		return nil, err
	}
	for p.i < len(p.toks) && (p.toks[p.i].kind == '+' || p.toks[p.i].kind == '-') {
		op := p.toks[p.i].kind
		p.i++
		r, err := p.term()
		if err != nil {
			return nil, err
		}
		l = &anode{op: op, left: l, right: r}
	}
	return l, nil
}

func (p *aparser) term() (*anode, error) {
	l, err := p.unary()
	if err != nil {
		return nil, err
	}
	for p.i < len(p.toks) && (p.toks[p.i].kind == '*' || p.toks[p.i].kind == '/' || p.toks[p.i].kind == '%') {
		op := p.toks[p.i].kind
		p.i++
		r, err := p.unary()
		if err != nil {
			return nil, err
		}
		l = &anode{op: op, left: l, right: r}
	}
	return l, nil
}

func (p *aparser) unary() (*anode, error) {
	t, err := p.need()
	if err != nil {
		return nil, err
	}
	switch t.kind {
	case '-':
		p.i++
		x, err := p.unary()
		if err != nil {
			return nil, err
		}
		return &anode{op: 'u', left: x}, nil
	case 'n':
		p.i++
		return &anode{op: 'n', val: t.val}, nil
	case '(':
		p.i++
		x, err := p.expr()
		if err != nil {
			return nil, err
		}
		c, err := p.need()
		if err != nil {
			return nil, err
		}
		if c.kind != ')' {
			return nil, fmt.Errorf("expected ')' at %d", c.pos)
		}
		p.i++
		return x, nil
	}
	return nil, fmt.Errorf("expected a number at %d", t.pos)
}

func aeval(n *anode) (int, error) {
	switch n.op {
	case 'n':
		return n.val, nil
	case 'u':
		v, err := aeval(n.left)
		return -v, err
	}
	a, err := aeval(n.left)
	if err != nil {
		return 0, err
	}
	b, err := aeval(n.right)
	if err != nil {
		return 0, err
	}
	switch n.op {
	case '+':
		return a + b, nil
	case '-':
		return a - b, nil
	case '*':
		return a * b, nil
	}
	if b == 0 {
		return 0, errors.New("division by zero")
	}
	if n.op == '/' {
		return a / b, nil
	}
	return a % b, nil
}

func eval_arith(src string) (int, error) {
	rs := []rune(src)
	for i, c := range rs {
		if !(c >= '0' && c <= '9') && c != ' ' && c != '+' && c != '-' && c != '*' && c != '/' && c != '%' && c != '(' && c != ')' {
			return 0, fmt.Errorf("unexpected character '%c' at %d", c, i)
		}
	}
	toks := []atok{}
	for i := 0; i < len(rs); {
		c := rs[i]
		if c == ' ' {
			i++
		} else if c >= '0' && c <= '9' {
			j := i
			for j < len(rs) && rs[j] >= '0' && rs[j] <= '9' {
				j++
			}
			v, _ := strconv.Atoi(string(rs[i:j]))
			toks = append(toks, atok{kind: 'n', val: v, pos: i})
			i = j
		} else {
			toks = append(toks, atok{kind: byte(c), pos: i})
			i++
		}
	}
	p := &aparser{toks: toks}
	tree, err := p.expr()
	if err != nil {
		return 0, err
	}
	if p.i < len(toks) {
		return 0, fmt.Errorf("unexpected token at %d", toks[p.i].pos)
	}
	return aeval(tree)
}
