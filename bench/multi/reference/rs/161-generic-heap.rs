// A binary heap in a Vec; `before(a, b)` is true when a belongs nearer the top.
fn heap_push<T: Clone>(h: &mut Vec<T>, x: T, before: fn(&T, &T) -> bool) {
    h.push(x);
    let mut i = h.len() - 1;
    while i > 0 {
        let p = (i - 1) / 2;
        if before(&h[i], &h[p]) {
            h.swap(i, p);
            i = p;
        } else {
            break;
        }
    }
}

fn heap_pop<T: Clone>(h: &mut Vec<T>, before: fn(&T, &T) -> bool) -> T {
    let top = h.swap_remove(0);
    let n = h.len();
    let mut i = 0;
    loop {
        let (l, r) = (2 * i + 1, 2 * i + 2);
        let mut b = i;
        if l < n && before(&h[l], &h[b]) {
            b = l;
        }
        if r < n && before(&h[r], &h[b]) {
            b = r;
        }
        if b == i {
            break;
        }
        h.swap(i, b);
        i = b;
    }
    top
}

fn medians<T: Ord + Clone>(xs: &[T]) -> Vec<T> {
    fn gt<T: Ord>(a: &T, b: &T) -> bool { a > b }
    fn lt<T: Ord>(a: &T, b: &T) -> bool { a < b }
    let mut lo: Vec<T> = Vec::new(); // max-heap
    let mut hi: Vec<T> = Vec::new(); // min-heap
    let mut out = Vec::with_capacity(xs.len());
    for x in xs {
        if lo.is_empty() || *x <= lo[0] {
            heap_push(&mut lo, x.clone(), gt::<T>);
        } else {
            heap_push(&mut hi, x.clone(), lt::<T>);
        }
        if lo.len() > hi.len() + 1 {
            let v = heap_pop(&mut lo, gt::<T>);
            heap_push(&mut hi, v, lt::<T>);
        } else if hi.len() > lo.len() {
            let v = heap_pop(&mut hi, lt::<T>);
            heap_push(&mut lo, v, gt::<T>);
        }
        out.push(lo[0].clone());
    }
    out
}

fn running_medians_int(xs: &[i64]) -> Vec<i64> {
    medians(xs)
}

fn running_medians_str(xs: &[String]) -> Vec<String> {
    medians(xs)
}
