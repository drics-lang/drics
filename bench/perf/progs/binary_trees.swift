indirect enum Tree {
    case leaf
    case node(Tree, Tree)
}

func make(_ depth: Int) -> Tree {
    if depth == 0 {
        return .node(.leaf, .leaf)
    }
    return .node(make(depth - 1), make(depth - 1))
}

func check(_ t: Tree) -> Int {
    switch t {
    case .leaf:
        return 0
    case let .node(l, r):
        return 1 + check(l) + check(r)
    }
}

func main() {
    let maxDepth = 13
    let stretch = check(make(maxDepth + 1))
    let longLived = make(maxDepth)
    var total = 0
    var depth = 4
    var iterations = 1 << maxDepth
    while depth <= maxDepth {
        for _ in 0..<iterations {
            total += check(make(depth))
        }
        iterations /= 4
        depth += 2
    }
    print(stretch, total, check(longLived))
}

main()
