#[derive(Debug, Clone, PartialEq)]
enum Tree {
    Leaf(i64),
    Node(Vec<Tree>),
}

#[derive(Debug, Clone, PartialEq)]
struct LeafAt {
    value: i64,
    depth: i64,
}

fn walk(t: &Tree, depth: i64, out: &mut Vec<LeafAt>) {
    match t {
        Tree::Leaf(v) => out.push(LeafAt { value: *v, depth }),
        Tree::Node(children) => {
            for c in children {
                walk(c, depth + 1, out);
            }
        }
    }
}

fn flatten(t: &Tree) -> Vec<LeafAt> {
    let mut out = Vec::new();
    walk(t, 0, &mut out);
    out
}
