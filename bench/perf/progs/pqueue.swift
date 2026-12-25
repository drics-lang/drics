// Swift's standard library has no priority queue: a binary min-heap of (t, id) tuples, which
// compare element by element with `<`.
struct MinHeap {
    var items: [(Int, Int)] = []

    var count: Int { items.count }

    mutating func push(_ x: (Int, Int)) {
        items.append(x)
        var i = items.count - 1
        while i > 0 {
            let p = (i - 1) / 2
            if !(items[i] < items[p]) { break }
            items.swapAt(i, p)
            i = p
        }
    }

    mutating func pop() -> (Int, Int)? {
        guard let top = items.first else { return nil }
        let last = items.removeLast()
        if !items.isEmpty {
            items[0] = last
            var i = 0
            let n = items.count
            while true {
                let l = 2 * i + 1
                let r = l + 1
                var m = i
                if l < n && items[l] < items[m] { m = l }
                if r < n && items[r] < items[m] { m = r }
                if m == i { break }
                items.swapAt(i, m)
                i = m
            }
        }
        return top
    }
}

func main() {
    var heap = MinHeap()
    var seed = 3
    var nextId = 0
    while nextId < 1000 {
        seed = (seed * 1103515245 + 12345) % 2147483648
        heap.push(((seed / 65536) % 1000, nextId))
        nextId += 1
    }
    var checksum = 0
    var last = 0
    for _ in 0..<150_000 {
        let (t, id) = heap.pop() ?? (0, 0)
        checksum = (checksum + t * (id % 7 + 1)) % 1000000007
        last = t
        seed = (seed * 1103515245 + 12345) % 2147483648
        heap.push((t + 1 + (seed / 65536) % 1000, nextId))
        nextId += 1
    }
    print(checksum, last, heap.count)
}

main()
