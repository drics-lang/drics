enum Expr {
    Num(i64),
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
}

struct Parser {
    toks: Vec<(char, i64, usize)>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<(char, i64, usize)> {
        self.toks.get(self.pos).copied()
    }

    fn expr(&mut self) -> Result<Expr, String> {
        let mut left = self.term()?;
        while let Some((op @ ('+' | '-'), _, _)) = self.peek() {
            self.pos += 1;
            left = Expr::Bin(op, Box::new(left), Box::new(self.term()?));
        }
        Ok(left)
    }

    fn term(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        while let Some((op @ ('*' | '/' | '%'), _, _)) = self.peek() {
            self.pos += 1;
            left = Expr::Bin(op, Box::new(left), Box::new(self.unary()?));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        match self.peek() {
            None => Err("unexpected end of input".to_string()),
            Some(('-', _, _)) => {
                self.pos += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some(('n', v, _)) => {
                self.pos += 1;
                Ok(Expr::Num(v))
            }
            Some(('(', _, _)) => {
                self.pos += 1;
                let e = self.expr()?;
                match self.peek() {
                    None => Err("unexpected end of input".to_string()),
                    Some((')', _, _)) => {
                        self.pos += 1;
                        Ok(e)
                    }
                    Some((_, _, p)) => Err(format!("expected ')' at {p}")),
                }
            }
            Some((_, _, p)) => Err(format!("expected a number at {p}")),
        }
    }
}

fn eval(e: &Expr) -> Result<i64, String> {
    match e {
        Expr::Num(n) => Ok(*n),
        Expr::Neg(x) => Ok(-eval(x)?),
        Expr::Bin(op, a, b) => {
            let (a, b) = (eval(a)?, eval(b)?);
            match op {
                '+' => Ok(a + b),
                '-' => Ok(a - b),
                '*' => Ok(a * b),
                _ if b == 0 => Err("division by zero".to_string()),
                '/' => Ok(a / b),
                _ => Ok(a % b),
            }
        }
    }
}

fn eval_arith(src: &str) -> Result<i64, String> {
    let chars: Vec<char> = src.chars().collect();
    if let Some(p) = chars.iter().position(|c| !c.is_ascii_digit() && !" +-*/%()".contains(*c)) {
        return Err(format!("unexpected character '{}' at {p}", chars[p]));
    }
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            toks.push(('n', s.parse::<i64>().unwrap(), start));
            continue;
        }
        if c != ' ' {
            toks.push((c, 0, i));
        }
        i += 1;
    }
    let mut p = Parser { toks, pos: 0 };
    let e = p.expr()?;
    if let Some((_, _, pos)) = p.peek() {
        return Err(format!("unexpected token at {pos}"));
    }
    eval(&e)
}
