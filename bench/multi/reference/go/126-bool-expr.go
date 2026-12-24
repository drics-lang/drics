package main

import (
	"errors"
	"fmt"
	"sort"
	"strconv"
	"strings"
)

type Expr interface{ isExpr() }

type Lit struct{ value bool }

type Var struct{ name string }

type Not struct{ inner Expr }

type And struct{ left, right Expr }

type Or struct{ left, right Expr }

func (Lit) isExpr() {}
func (Var) isExpr() {}
func (Not) isExpr() {}
func (And) isExpr() {}
func (Or) isExpr()  {}

var errSyntax = errors.New("syntax error")

func boolTokens(src string) ([]string, error) {
	var toks []string
	i := 0
	for i < len(src) {
		c := src[i]
		switch {
		case c == ' ':
			i++
		case strings.IndexByte("!&|()", c) >= 0:
			toks = append(toks, string(c))
			i++
		case c >= 'a' && c <= 'z':
			j := i
			for j < len(src) && src[j] >= 'a' && src[j] <= 'z' {
				j++
			}
			toks = append(toks, src[i:j])
			i = j
		default:
			return nil, fmt.Errorf("bad character at %d", len([]rune(src[:i])))
		}
	}
	return toks, nil
}

type boolParser struct {
	t   []string
	pos int
}

func (p *boolParser) peek() string {
	if p.pos < len(p.t) {
		return p.t[p.pos]
	}
	return ""
}

func (p *boolParser) or() (Expr, error) {
	e, err := p.and()
	for err == nil && p.peek() == "|" {
		p.pos++
		var r Expr
		r, err = p.and()
		e = Or{e, r}
	}
	return e, err
}

func (p *boolParser) and() (Expr, error) {
	e, err := p.not()
	for err == nil && p.peek() == "&" {
		p.pos++
		var r Expr
		r, err = p.not()
		e = And{e, r}
	}
	return e, err
}

func (p *boolParser) not() (Expr, error) {
	t := p.peek()
	if t == "" || t == "&" || t == "|" || t == ")" {
		return nil, errSyntax
	}
	p.pos++
	switch t {
	case "!":
		e, err := p.not()
		return Not{e}, err
	case "(":
		e, err := p.or()
		if err != nil {
			return nil, err
		}
		if p.peek() != ")" {
			return nil, errSyntax
		}
		p.pos++
		return e, nil
	case "true":
		return Lit{true}, nil
	case "false":
		return Lit{false}, nil
	}
	return Var{t}, nil
}

func parse_bool(src string) (Expr, error) {
	t, err := boolTokens(src)
	if err != nil {
		return nil, err
	}
	p := &boolParser{t: t}
	e, err := p.or()
	if err != nil {
		return nil, err
	}
	if p.pos != len(t) {
		return nil, errSyntax
	}
	return e, nil
}

func eval_bool(e Expr, env map[string]bool) (bool, error) {
	switch x := e.(type) {
	case Lit:
		return x.value, nil
	case Var:
		v, ok := env[x.name]
		if !ok {
			return false, errors.New("unbound " + x.name)
		}
		return v, nil
	case Not:
		v, err := eval_bool(x.inner, env)
		return !v, err
	case And:
		a, err := eval_bool(x.left, env)
		if err != nil || !a {
			return false, err
		}
		return eval_bool(x.right, env)
	case Or:
		a, err := eval_bool(x.left, env)
		if err != nil || a {
			return a, err
		}
		return eval_bool(x.right, env)
	}
	return false, errSyntax
}

func boolVars(e Expr, out map[string]bool) {
	switch x := e.(type) {
	case Var:
		out[x.name] = true
	case Not:
		boolVars(x.inner, out)
	case And:
		boolVars(x.left, out)
		boolVars(x.right, out)
	case Or:
		boolVars(x.left, out)
		boolVars(x.right, out)
	}
}

func truth_table(src string) ([]string, error) {
	e, err := parse_bool(src)
	if err != nil {
		return nil, err
	}
	set := map[string]bool{}
	boolVars(e, set)
	names := make([]string, 0, len(set))
	for n := range set {
		names = append(names, n)
	}
	sort.Strings(names)
	n := len(names)
	var rows []string
	for k := 0; k < 1<<n; k++ {
		env := map[string]bool{}
		cells := []string{}
		for i, name := range names {
			bit := (k >> (n - 1 - i)) & 1
			env[name] = bit == 1
			cells = append(cells, strconv.Itoa(bit))
		}
		r, err := eval_bool(e, env)
		if err != nil {
			return nil, err
		}
		if r {
			cells = append(cells, "1")
		} else {
			cells = append(cells, "0")
		}
		rows = append(rows, strings.Join(cells, " "))
	}
	return rows, nil
}
