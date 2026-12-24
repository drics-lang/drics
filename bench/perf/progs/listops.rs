fn main() {
    let mut stack: Vec<i64> = Vec::new();
    let mut total: i64 = 0;
    let mut i: i64 = 0;
    while i < 2_000_000 {
        stack.push(i % 1000);
        if i % 3 == 2 {
            total += stack.pop().unwrap_or(0);
        }
        i += 1;
    }
    let snapshot = stack.clone();
    let mut j = 0;
    while j < 600_000 {
        stack[j] = 0;
        total += snapshot[j];
        j += 1;
    }
    while let Some(x) = stack.pop() {
        total += x;
    }
    println!("{} {} {}", total, snapshot.len(), stack.len());
}
