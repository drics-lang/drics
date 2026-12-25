import heapq


def main():
    heap = []
    seed = 3
    next_id = 0
    while next_id < 1000:
        seed = (seed * 1103515245 + 12345) % 2147483648
        heapq.heappush(heap, ((seed // 65536) % 1000, next_id))
        next_id += 1
    checksum = 0
    last = 0
    for _ in range(150000):
        t, id_ = heapq.heappop(heap)
        checksum = (checksum + t * (id_ % 7 + 1)) % 1000000007
        last = t
        seed = (seed * 1103515245 + 12345) % 2147483648
        heapq.heappush(heap, (t + 1 + (seed // 65536) % 1000, next_id))
        next_id += 1
    print(checksum, last, len(heap))


main()
