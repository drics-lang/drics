package main

import (
	"errors"
	"fmt"
)

type Instr interface{ isInstr() }

type Push struct{ n int }

type Pop struct{}

type Add struct{}

type Sub struct{}

type Mul struct{}

type Div struct{}

type Mod struct{}

type Dup struct{}

type Swap struct{}

type Over struct{}

type Jump struct{ target int }

type JumpIfZero struct{ target int }

type Call struct{ target int }

type Ret struct{}

type Halt struct{}

func (Push) isInstr()       {}
func (Pop) isInstr()        {}
func (Add) isInstr()        {}
func (Sub) isInstr()        {}
func (Mul) isInstr()        {}
func (Div) isInstr()        {}
func (Mod) isInstr()        {}
func (Dup) isInstr()        {}
func (Swap) isInstr()       {}
func (Over) isInstr()       {}
func (Jump) isInstr()       {}
func (JumpIfZero) isInstr() {}
func (Call) isInstr()       {}
func (Ret) isInstr()        {}
func (Halt) isInstr()       {}

func need(in Instr) int {
	switch in.(type) {
	case Pop, Dup, JumpIfZero:
		return 1
	case Add, Sub, Mul, Div, Mod, Swap, Over:
		return 2
	}
	return 0
}

func run(program []Instr) ([]int, error) {
	st, calls := []int{}, []int{}
	pc, steps, n := 0, 0, len(program)
	for pc != n {
		if steps == 100000 {
			return nil, errors.New("step limit exceeded")
		}
		steps++
		in := program[pc]
		if len(st) < need(in) {
			return nil, fmt.Errorf("stack underflow at %d", pc)
		}
		badTarget := func(t int) error {
			if t < 0 || t > n {
				return fmt.Errorf("bad jump target %d at %d", t, pc)
			}
			return nil
		}
		next := pc + 1
		top := len(st) - 1
		switch x := in.(type) {
		case Push:
			st = append(st, x.n)
		case Pop:
			st = st[:top]
		case Add, Sub, Mul, Div, Mod:
			a, b := st[top-1], st[top]
			var r int
			switch in.(type) {
			case Add:
				r = a + b
			case Sub:
				r = a - b
			case Mul:
				r = a * b
			default:
				if b == 0 {
					return nil, fmt.Errorf("division by zero at %d", pc)
				}
				if _, ok := in.(Div); ok {
					r = a / b
				} else {
					r = a % b
				}
			}
			st = append(st[:top-1], r)
		case Dup:
			st = append(st, st[top])
		case Over:
			st = append(st, st[top-1])
		case Swap:
			st[top], st[top-1] = st[top-1], st[top]
		case Jump:
			if err := badTarget(x.target); err != nil {
				return nil, err
			}
			next = x.target
		case JumpIfZero:
			v := st[top]
			st = st[:top]
			if err := badTarget(x.target); err != nil {
				return nil, err
			}
			if v == 0 {
				next = x.target
			}
		case Call:
			if err := badTarget(x.target); err != nil {
				return nil, err
			}
			calls = append(calls, pc+1)
			next = x.target
		case Ret:
			if len(calls) == 0 {
				return nil, fmt.Errorf("return without call at %d", pc)
			}
			next = calls[len(calls)-1]
			calls = calls[:len(calls)-1]
		case Halt:
			return st, nil
		}
		pc = next
	}
	return st, nil
}
