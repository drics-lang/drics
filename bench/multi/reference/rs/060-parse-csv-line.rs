fn parse_csv_line(line: &str) -> Result<Vec<String>, String> {
    let cs: Vec<char> = line.chars().collect();
    let n = cs.len();
    let mut fields = Vec::new();
    let mut i = 0;
    loop {
        if i < n && cs[i] == '"' {
            i += 1;
            let mut buf = String::new();
            loop {
                if i >= n {
                    return Err("unterminated quote".to_string());
                }
                if cs[i] == '"' {
                    if i + 1 < n && cs[i + 1] == '"' {
                        buf.push('"');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    buf.push(cs[i]);
                    i += 1;
                }
            }
            if i < n && cs[i] != ',' {
                return Err(format!("expected comma at {}", i));
            }
            fields.push(buf);
        } else {
            let start = i;
            while i < n && cs[i] != ',' {
                if cs[i] == '"' {
                    return Err(format!("quote in unquoted field at {}", i));
                }
                i += 1;
            }
            fields.push(cs[start..i].iter().collect());
        }
        if i >= n {
            return Ok(fields);
        }
        i += 1;
    }
}
