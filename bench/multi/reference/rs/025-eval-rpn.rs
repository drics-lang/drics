fn eval_rpn(expr: &str) -> Result<i64, String> {
    let mut stack: Vec<i64> = Vec::new();
    let mut any = false;
    for tok in expr.split_whitespace() {
        any = true;
        match tok {
            "+" | "-" | "*" | "/" => {
                if stack.len() < 2 {
                    return Err("stack underflow".to_string());
                }
                let b = stack.pop().unwrap();
                let a = stack.pop().unwrap();
                stack.push(match tok {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    _ => {
                        if b == 0 {
                            return Err("division by zero".to_string());
                        }
                        a / b
                    }
                });
            }
            _ => {
                let n = tok.parse::<i64>().map_err(|_| format!("invalid token: {tok}"))?;
                stack.push(n);
            }
        }
    }
    if !any {
        return Err("empty expression".to_string());
    }
    if stack.len() != 1 {
        return Err("leftover values".to_string());
    }
    Ok(stack[0])
}
