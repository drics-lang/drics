#[derive(Debug, Clone, PartialEq)]
enum Ty {
    TInt,
    TBool,
    TFun(Box<Ty>, Box<Ty>),
}

#[derive(Debug, Clone, PartialEq)]
enum Term {
    Lit(i64),
    BoolLit(bool),
    Var(String),
    Add(Box<Term>, Box<Term>),
    Eq(Box<Term>, Box<Term>),
    If(Box<Term>, Box<Term>, Box<Term>),
    Lam(String, Ty, Box<Term>),
    App(Box<Term>, Box<Term>),
    Let(String, Box<Term>, Box<Term>),
}

fn show(t: &Ty) -> String {
    match t {
        Ty::TInt => "Int".to_string(),
        Ty::TBool => "Bool".to_string(),
        Ty::TFun(a, b) => match **a {
            Ty::TFun(..) => format!("({}) -> {}", show(a), show(b)),
            _ => format!("{} -> {}", show(a), show(b)),
        },
    }
}

fn check(t: &Term, env: &mut Vec<(String, Ty)>) -> Result<Ty, String> {
    match t {
        Term::Lit(_) => Ok(Ty::TInt),
        Term::BoolLit(_) => Ok(Ty::TBool),
        Term::Var(x) => env
            .iter()
            .rev()
            .find(|(n, _)| n == x)
            .map(|(_, ty)| ty.clone())
            .ok_or_else(|| format!("unbound variable: {x}")),
        Term::Add(a, b) => {
            let (ta, tb) = (check(a, env)?, check(b, env)?);
            for ty in [&ta, &tb] {
                if *ty != Ty::TInt {
                    return Err(format!("Add expects Int, got {}", show(ty)));
                }
            }
            Ok(Ty::TInt)
        }
        Term::Eq(a, b) => {
            let (ta, tb) = (check(a, env)?, check(b, env)?);
            if ta != tb {
                return Err(format!("Eq operands differ: {} vs {}", show(&ta), show(&tb)));
            }
            if let Ty::TFun(..) = ta {
                return Err(format!("Eq cannot compare functions: {}", show(&ta)));
            }
            Ok(Ty::TBool)
        }
        Term::If(c, x, y) => {
            let (tc, tx, ty) = (check(c, env)?, check(x, env)?, check(y, env)?);
            if tc != Ty::TBool {
                return Err(format!("If condition must be Bool, got {}", show(&tc)));
            }
            if tx != ty {
                return Err(format!("If branches differ: {} vs {}", show(&tx), show(&ty)));
            }
            Ok(tx)
        }
        Term::Lam(x, ty, body) => {
            env.push((x.clone(), ty.clone()));
            let tb = check(body, env);
            env.pop();
            Ok(Ty::TFun(Box::new(ty.clone()), Box::new(tb?)))
        }
        Term::App(f, a) => {
            let (tf, ta) = (check(f, env)?, check(a, env)?);
            match tf {
                Ty::TFun(p, r) if *p == ta => Ok(*r),
                Ty::TFun(p, _) => Err(format!("argument mismatch: expected {}, got {}", show(&p), show(&ta))),
                _ => Err(format!("cannot apply a value of type {}", show(&tf))),
            }
        }
        Term::Let(x, v, body) => {
            let tv = check(v, env)?;
            env.push((x.clone(), tv));
            let tb = check(body, env);
            env.pop();
            tb
        }
    }
}

fn type_of(t: &Term) -> Result<String, String> {
    check(t, &mut Vec::new()).map(|ty| show(&ty))
}
