fn generate(n: i64) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut seed: i64 = 5;
    for i in 0..n {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        let r = seed / 65536;
        let flag = match r % 3 {
            0 => "true",
            1 => "false",
            _ => "null",
        };
        parts.push(format!(
            "{{\"id\": {}, \"v\":{},\"s\": \"w{}\", \"ok\":{}, \"t\": [{},{}]}}",
            i,
            seed % 100000,
            r % 97,
            flag,
            r % 10,
            r % 1000
        ));
    }
    "[".to_string() + &parts.join(", ") + "]"
}

fn main() {
    let text = generate(std::hint::black_box(15000));
    let cs = text.as_bytes();
    let n = cs.len();
    let (mut tokens, mut strings, mut str_len, mut numbers, mut num_sum, mut words) =
        (0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    let mut i = 0;
    while i < n {
        let c = cs[i];
        if c == b' ' {
            i += 1;
        } else if c == b'"' {
            i += 1;
            let start = i;
            while cs[i] != b'"' {
                i += 1;
            }
            str_len += (i - start) as i64;
            i += 1;
            strings += 1;
            tokens += 1;
        } else if c.is_ascii_digit() {
            let mut v: i64 = 0;
            while i < n && cs[i].is_ascii_digit() {
                v = v * 10 + (cs[i] - b'0') as i64;
                i += 1;
            }
            numbers += 1;
            num_sum = (num_sum + v) % 1000000007;
            tokens += 1;
        } else if c.is_ascii_lowercase() {
            while i < n && cs[i].is_ascii_lowercase() {
                i += 1;
            }
            words += 1;
            tokens += 1;
        } else {
            tokens += 1;
            i += 1;
        }
    }
    println!(
        "{} {} {} {} {} {} {}",
        n, tokens, strings, str_len, numbers, num_sum, words
    );
}
