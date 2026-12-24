#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i64),
    Var(String),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Let(String, Box<Expr>, Box<Expr>),
}

fn eval_in(e: &Expr, env: &mut Vec<(String, i64)>) -> Result<i64, String> {
    match e {
        Expr::Num(n) => Ok(*n),
        Expr::Var(name) => env
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|&(_, v)| v)
            .ok_or_else(|| format!("unbound variable: {name}")),
        Expr::Add(a, b) => Ok(eval_in(a, env)? + eval_in(b, env)?),
        Expr::Sub(a, b) => Ok(eval_in(a, env)? - eval_in(b, env)?),
        Expr::Mul(a, b) => Ok(eval_in(a, env)? * eval_in(b, env)?),
        Expr::Div(a, b) => {
            let (x, y) = (eval_in(a, env)?, eval_in(b, env)?);
            if y == 0 {
                return Err("division by zero".to_string());
            }
            Ok(x / y)
        }
        Expr::Let(name, value, body) => {
            let v = eval_in(value, env)?;
            env.push((name.clone(), v));
            let result = eval_in(body, env);
            env.pop();
            result
        }
    }
}

fn eval_expr(e: &Expr) -> Result<i64, String> {
    eval_in(e, &mut Vec::new())
}
