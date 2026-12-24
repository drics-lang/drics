package main

import "errors"

type Ty interface{ isTy() }

type TInt struct{}

type TBool struct{}

type TFun struct{ arg Ty; result Ty }

func (TInt) isTy()  {}
func (TBool) isTy() {}
func (TFun) isTy()  {}

type Term interface{ isTerm() }

type Lit struct{ n int }

type BoolLit struct{ b bool }

type Var struct{ name string }

type Add struct{ left Term; right Term }

type Eq struct{ left Term; right Term }

type If struct{ cond Term; then Term; orelse Term }

type Lam struct{ param string; ty Ty; body Term }

type App struct{ fn Term; arg Term }

type Let struct{ name string; value Term; body Term }

func (Lit) isTerm()     {}
func (BoolLit) isTerm() {}
func (Var) isTerm()     {}
func (Add) isTerm()     {}
func (Eq) isTerm()      {}
func (If) isTerm()      {}
func (Lam) isTerm()     {}
func (App) isTerm()     {}
func (Let) isTerm()     {}

func show(t Ty) string {
	switch x := t.(type) {
	case TInt:
		return "Int"
	case TBool:
		return "Bool"
	case TFun:
		l := show(x.arg)
		if _, ok := x.arg.(TFun); ok {
			l = "(" + l + ")"
		}
		return l + " -> " + show(x.result)
	}
	return "?"
}

func same(a, b Ty) bool {
	fa, oka := a.(TFun)
	fb, okb := b.(TFun)
	if oka && okb {
		return same(fa.arg, fb.arg) && same(fa.result, fb.result)
	}
	if oka || okb {
		return false
	}
	_, ia := a.(TInt)
	_, ib := b.(TInt)
	return ia == ib
}

type scope struct {
	name string
	ty   Ty
	up   *scope
}

func check(t Term, env *scope) (Ty, error) {
	switch x := t.(type) {
	case Lit:
		return TInt{}, nil
	case BoolLit:
		return TBool{}, nil
	case Var:
		for s := env; s != nil; s = s.up {
			if s.name == x.name {
				return s.ty, nil
			}
		}
		return nil, errors.New("unbound variable: " + x.name)
	case Add:
		a, err := check(x.left, env)
		if err != nil {
			return nil, err
		}
		b, err := check(x.right, env)
		if err != nil {
			return nil, err
		}
		if !same(a, TInt{}) {
			return nil, errors.New("Add expects Int, got " + show(a))
		}
		if !same(b, TInt{}) {
			return nil, errors.New("Add expects Int, got " + show(b))
		}
		return TInt{}, nil
	case Eq:
		a, err := check(x.left, env)
		if err != nil {
			return nil, err
		}
		b, err := check(x.right, env)
		if err != nil {
			return nil, err
		}
		if !same(a, b) {
			return nil, errors.New("Eq operands differ: " + show(a) + " vs " + show(b))
		}
		if _, ok := a.(TFun); ok {
			return nil, errors.New("Eq cannot compare functions: " + show(a))
		}
		return TBool{}, nil
	case If:
		c, err := check(x.cond, env)
		if err != nil {
			return nil, err
		}
		a, err := check(x.then, env)
		if err != nil {
			return nil, err
		}
		b, err := check(x.orelse, env)
		if err != nil {
			return nil, err
		}
		if !same(c, TBool{}) {
			return nil, errors.New("If condition must be Bool, got " + show(c))
		}
		if !same(a, b) {
			return nil, errors.New("If branches differ: " + show(a) + " vs " + show(b))
		}
		return a, nil
	case Lam:
		b, err := check(x.body, &scope{x.param, x.ty, env})
		if err != nil {
			return nil, err
		}
		return TFun{arg: x.ty, result: b}, nil
	case App:
		f, err := check(x.fn, env)
		if err != nil {
			return nil, err
		}
		a, err := check(x.arg, env)
		if err != nil {
			return nil, err
		}
		ft, ok := f.(TFun)
		if !ok {
			return nil, errors.New("cannot apply a value of type " + show(f))
		}
		if !same(ft.arg, a) {
			return nil, errors.New("argument mismatch: expected " + show(ft.arg) + ", got " + show(a))
		}
		return ft.result, nil
	case Let:
		v, err := check(x.value, env)
		if err != nil {
			return nil, err
		}
		return check(x.body, &scope{x.name, v, env})
	}
	return nil, errors.New("unknown term")
}

func type_of(t Term) (string, error) {
	ty, err := check(t, nil)
	if err != nil {
		return "", err
	}
	return show(ty), nil
}
