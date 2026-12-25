package main

import "fmt"

// A tree is nil (a leaf) or a node with two children.
type Node struct {
	left, right *Node
}

func makeTree(depth int64) *Node {
	if depth == 0 {
		return &Node{nil, nil}
	}
	return &Node{makeTree(depth - 1), makeTree(depth - 1)}
}

func check(t *Node) int64 {
	if t == nil {
		return 0
	}
	return 1 + check(t.left) + check(t.right)
}

func main() {
	maxDepth := int64(13)
	stretch := check(makeTree(maxDepth + 1))
	longLived := makeTree(maxDepth)
	var total int64
	depth := int64(4)
	iterations := int64(1) << maxDepth
	for depth <= maxDepth {
		for i := int64(0); i < iterations; i++ {
			total += check(makeTree(depth))
		}
		iterations /= 4
		depth += 2
	}
	fmt.Println(stretch, total, check(longLived))
}
