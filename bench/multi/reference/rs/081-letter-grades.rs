use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grade {
    A,
    B,
    C,
    D,
    F,
}

#[derive(Debug, Clone, PartialEq)]
struct Student {
    name: String,
    score: i64,
}

fn letter_grades(students: &[Student]) -> Result<HashMap<String, Grade>, String> {
    let mut out = HashMap::new();
    for s in students {
        if !(0..=100).contains(&s.score) {
            return Err(format!("bad score for {}", s.name));
        }
        if out.contains_key(&s.name) {
            return Err(format!("duplicate {}", s.name));
        }
        let g = match s.score {
            90..=100 => Grade::A,
            80..=89 => Grade::B,
            70..=79 => Grade::C,
            60..=69 => Grade::D,
            _ => Grade::F,
        };
        out.insert(s.name.clone(), g);
    }
    Ok(out)
}
