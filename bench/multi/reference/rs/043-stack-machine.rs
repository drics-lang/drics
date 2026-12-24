#[derive(Debug, Clone, PartialEq)]
enum Instr {
    Push(i64),
    Pop,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Dup,
    Swap,
    Over,
    Jump(i64),
    JumpIfZero(i64),
    Call(i64),
    Ret,
    Halt,
}

fn run(program: &[Instr]) -> Result<Vec<i64>, String> {
    use Instr::*;
    let n = program.len() as i64;
    let mut stack: Vec<i64> = Vec::new();
    let mut calls: Vec<i64> = Vec::new();
    let mut pc: i64 = 0;
    let mut steps = 0;
    while pc != n {
        if steps == 100_000 {
            return Err("step limit exceeded".to_string());
        }
        steps += 1;
        let ins = &program[pc as usize];
        let need = match ins {
            Pop | Dup | JumpIfZero(_) => 1,
            Add | Sub | Mul | Div | Mod | Swap | Over => 2,
            _ => 0,
        };
        if stack.len() < need {
            return Err(format!("stack underflow at {pc}"));
        }
        let mut next = pc + 1;
        match ins {
            Push(v) => stack.push(*v),
            Pop => {
                stack.pop();
            }
            Add | Sub | Mul | Div | Mod => {
                let b = stack.pop().unwrap();
                let a = stack.pop().unwrap();
                if matches!(ins, Div | Mod) && b == 0 {
                    return Err(format!("division by zero at {pc}"));
                }
                stack.push(match ins {
                    Add => a + b,
                    Sub => a - b,
                    Mul => a * b,
                    Div => a / b,
                    _ => a % b,
                });
            }
            Dup => stack.push(*stack.last().unwrap()),
            Over => stack.push(stack[stack.len() - 2]),
            Swap => {
                let l = stack.len();
                stack.swap(l - 1, l - 2);
            }
            Jump(t) | JumpIfZero(t) | Call(t) => {
                let top = if matches!(ins, JumpIfZero(_)) { stack.pop() } else { None };
                if *t < 0 || *t > n {
                    return Err(format!("bad jump target {t} at {pc}"));
                }
                match ins {
                    Jump(_) => next = *t,
                    Call(_) => {
                        calls.push(pc + 1);
                        next = *t;
                    }
                    _ => {
                        if top == Some(0) {
                            next = *t;
                        }
                    }
                }
            }
            Ret => match calls.pop() {
                Some(r) => next = r,
                None => return Err(format!("return without call at {pc}")),
            },
            Halt => break,
        }
        pc = next;
    }
    Ok(stack)
}
