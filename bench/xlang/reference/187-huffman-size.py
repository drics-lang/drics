import heapq
from collections import Counter


def huffman_bits(text: str) -> int:
    c = Counter(text)
    if len(c) == 0:
        return 0
    if len(c) == 1:
        return len(text)
    h = list(c.values())
    heapq.heapify(h)
    total = 0
    while len(h) > 1:
        a = heapq.heappop(h)
        b = heapq.heappop(h)
        total += a + b
        heapq.heappush(h, a + b)
    return total
