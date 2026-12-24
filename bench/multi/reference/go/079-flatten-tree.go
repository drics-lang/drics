package main

type Tree interface{ isTree() }

type Leaf struct{ value int }

type Node struct{ children []Tree }

func (Leaf) isTree() {}
func (Node) isTree() {}

type LeafAt struct {
	value int
	depth int
}

func walkTree(t Tree, depth int, out []LeafAt) []LeafAt {
	switch x := t.(type) {
	case Leaf:
		return append(out, LeafAt{value: x.value, depth: depth})
	case Node:
		for _, c := range x.children {
			out = walkTree(c, depth+1, out)
		}
	}
	return out
}

func flatten(t Tree) []LeafAt {
	return walkTree(t, 0, []LeafAt{})
}
