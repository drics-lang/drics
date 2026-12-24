fn strip_comments(src: &str) -> Result<String, String> {
    let cs: Vec<char> = src.chars().collect();
    let n = cs.len();
    let mut out = String::new();
    let mut i = 0;
    let mut line = 1;
    while i < n {
        let c = cs[i];
        let next = cs.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < n && cs[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut j = i + 2;
            loop {
                if j + 1 >= n {
                    return Err("unterminated comment".to_string());
                }
                if cs[j] == '*' && cs[j + 1] == '/' {
                    break;
                }
                if cs[j] == '\n' {
                    line += 1;
                }
                j += 1;
            }
            out.push(' ');
            i = j + 2;
        } else if c == '"' || c == '\'' {
            let mut j = i + 1;
            loop {
                if j >= n || cs[j] == '\n' {
                    return Err(format!("unterminated string on line {}", line));
                }
                if cs[j] == '\\' {
                    j += 1;
                    if j < n && cs[j] != '\n' {
                        j += 1;
                    }
                } else if cs[j] == c {
                    break;
                } else {
                    j += 1;
                }
            }
            out.extend(&cs[i..=j]);
            i = j + 1;
        } else {
            if c == '\n' {
                line += 1;
            }
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}
