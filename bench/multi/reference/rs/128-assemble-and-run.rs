use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
enum Instr {
    Load(String, i64),
    Move(String, String),
    Add(String, String),
    Sub(String, String),
    Mul(String, String),
    Jump(i64),
    JumpZero(String, i64),
    Out(String),
    Halt,
}

fn split_line(line: &str) -> (Option<String>, Vec<String>) {
    let code = match line.find(';') {
        Some(k) => &line[..k],
        None => line,
    };
    let mut words: Vec<String> = code.split(' ').filter(|w| !w.is_empty()).map(String::from).collect();
    if let Some(first) = words.first() {
        if let Some(name) = first.strip_suffix(':') {
            let label = name.to_string();
            words.remove(0);
            return (Some(label), words);
        }
    }
    (None, words)
}

fn good_label(name: &str) -> bool {
    let mut cs = name.chars();
    match cs.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn good_number(w: &str) -> bool {
    let body = w.strip_prefix('-').unwrap_or(w);
    (1..=9).contains(&body.len()) && body.chars().all(|c| c.is_ascii_digit())
}

fn spec(name: &str) -> Option<&'static str> {
    Some(match name {
        "load" => "rn",
        "move" | "add" | "sub" | "mul" => "rr",
        "jump" => "l",
        "jz" => "rl",
        "out" => "r",
        "halt" => "",
        _ => return None,
    })
}

fn assemble(src: &str) -> Result<Vec<Instr>, String> {
    let lines: Vec<&str> = src.split('\n').collect();
    let mut labels: HashMap<String, i64> = HashMap::new();
    let mut count = 0i64;
    for line in &lines {
        let (label, words) = split_line(line);
        if let Some(l) = label {
            if good_label(&l) {
                labels.entry(l).or_insert(count);
            }
        }
        if !words.is_empty() {
            count += 1;
        }
    }
    let mut seen = HashSet::new();
    let mut prog = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let n = i + 1;
        let (label, words) = split_line(line);
        if let Some(l) = label {
            if !good_label(&l) {
                return Err(format!("line {}: bad label {}", n, l));
            }
            if !seen.insert(l.clone()) {
                return Err(format!("line {}: duplicate label {}", n, l));
            }
        }
        if words.is_empty() {
            continue;
        }
        let name = words[0].as_str();
        let kinds = spec(name).ok_or_else(|| format!("line {}: unknown instruction {}", n, name))?;
        let ops = &words[1..];
        if ops.len() != kinds.len() {
            return Err(format!("line {}: wrong operand count", n));
        }
        let mut regs = Vec::new();
        let mut nums = Vec::new();
        for (kind, w) in kinds.chars().zip(ops) {
            match kind {
                'r' => {
                    let b = w.as_bytes();
                    if b.len() != 1 || !(b'a'..=b'h').contains(&b[0]) {
                        return Err(format!("line {}: bad register {}", n, w));
                    }
                    regs.push(w.clone());
                }
                'n' => {
                    if !good_number(w) {
                        return Err(format!("line {}: bad number {}", n, w));
                    }
                    nums.push(w.parse::<i64>().unwrap());
                }
                _ => match labels.get(w) {
                    Some(t) => nums.push(*t),
                    None => return Err(format!("line {}: unknown label {}", n, w)),
                },
            }
        }
        prog.push(match name {
            "load" => Instr::Load(regs[0].clone(), nums[0]),
            "move" => Instr::Move(regs[0].clone(), regs[1].clone()),
            "add" => Instr::Add(regs[0].clone(), regs[1].clone()),
            "sub" => Instr::Sub(regs[0].clone(), regs[1].clone()),
            "mul" => Instr::Mul(regs[0].clone(), regs[1].clone()),
            "jump" => Instr::Jump(nums[0]),
            "jz" => Instr::JumpZero(regs[0].clone(), nums[0]),
            "out" => Instr::Out(regs[0].clone()),
            _ => Instr::Halt,
        });
    }
    Ok(prog)
}

fn ri(r: &str) -> usize {
    (r.as_bytes()[0] - b'a') as usize
}

fn run_program(prog: &[Instr], limit: i64) -> Result<Vec<i64>, String> {
    const BOUND: i64 = 1_000_000_000;
    let mut regs = [0i64; 8];
    let mut out = Vec::new();
    let n = prog.len() as i64;
    let mut pc: i64 = 0;
    let mut steps = 0i64;
    while pc != n {
        if steps == limit {
            return Err("step limit exceeded".to_string());
        }
        steps += 1;
        let mut next = pc + 1;
        let mut write: Option<(usize, i64)> = None;
        match &prog[pc as usize] {
            Instr::Load(r, v) => write = Some((ri(r), *v)),
            Instr::Move(d, s) => write = Some((ri(d), regs[ri(s)])),
            Instr::Add(d, s) => write = Some((ri(d), regs[ri(d)] + regs[ri(s)])),
            Instr::Sub(d, s) => write = Some((ri(d), regs[ri(d)] - regs[ri(s)])),
            Instr::Mul(d, s) => write = Some((ri(d), regs[ri(d)] * regs[ri(s)])),
            Instr::Jump(t) => {
                if *t < 0 || *t > n {
                    return Err(format!("bad jump at {}", pc));
                }
                next = *t;
            }
            Instr::JumpZero(r, t) => {
                if regs[ri(r)] == 0 {
                    if *t < 0 || *t > n {
                        return Err(format!("bad jump at {}", pc));
                    }
                    next = *t;
                }
            }
            Instr::Out(r) => out.push(regs[ri(r)]),
            Instr::Halt => return Ok(out),
        }
        if let Some((k, v)) = write {
            if !(-BOUND..=BOUND).contains(&v) {
                return Err(format!("overflow at {}", pc));
            }
            regs[k] = v;
        }
        pc = next;
    }
    Ok(out)
}

fn assemble_and_run(src: &str, limit: i64) -> Result<Vec<i64>, String> {
    run_program(&assemble(src)?, limit)
}
