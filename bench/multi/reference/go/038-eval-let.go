package main

import "errors"

type Expr interface{ isExpr() }

type Num struct{ n int }

type Var struct{ name string }

type Add struct{ left Expr; right Expr }

type Sub struct{ left Expr; right Expr }

type Mul struct{ left Expr; right Expr }

type Div struct{ left Expr; right Expr }

type Let struct{ name string; value Expr; body Expr }

func (Num) isExpr() {}
func (Var) isExpr() {}
func (Add) isExpr() {}
func (Sub) isExpr() {}
func (Mul) isExpr() {}
func (Div) isExpr() {}
func (Let) isExpr() {}

type binding struct {
	name  string
	value int
}

func eval_expr(e Expr) (int, error) { return evalIn(e, nil) }

func evalIn(e Expr, env []binding) (int, error) {
	bin := func(l, r Expr, op func(a, b int) (int, error)) (int, error) {
		a, err := evalIn(l, env)
		if err != nil {
			return 0, err
		}
		b, err := evalIn(r, env)
		if err != nil {
			return 0, err
		}
		return op(a, b)
	}
	switch x := e.(type) {
	case Num:
		return x.n, nil
	case Var:
		for i := len(env) - 1; i >= 0; i-- {
			if env[i].name == x.name {
				return env[i].value, nil
			}
		}
		return 0, errors.New("unbound variable: " + x.name)
	case Add:
		return bin(x.left, x.right, func(a, b int) (int, error) { return a + b, nil })
	case Sub:
		return bin(x.left, x.right, func(a, b int) (int, error) { return a - b, nil })
	case Mul:
		return bin(x.left, x.right, func(a, b int) (int, error) { return a * b, nil })
	case Div:
		return bin(x.left, x.right, func(a, b int) (int, error) {
			if b == 0 {
				return 0, errors.New("division by zero")
			}
			return a / b, nil
		})
	case Let:
		v, err := evalIn(x.value, env)
		if err != nil {
			return 0, err
		}
		inner := append(append([]binding{}, env...), binding{x.name, v})
		return evalIn(x.body, inner)
	}
	panic("unknown expression")
}
