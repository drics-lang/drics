def most_common_word(text: str) -> str | None:
    counts: dict[str, int] = {}
    for word in text.split(' '):
        if not word:
            continue
        key = word.lower()
        counts[key] = counts.get(key, 0) + 1
    if not counts:
        return None
    # dict preserves first-occurrence order, and max() returns the first
    # maximal element, so ties go to the earliest-occurring word.
    return max(counts, key=counts.get)


if __name__ == "__main__":
    assert most_common_word('the cat and the hat') == 'the'
    assert most_common_word('') is None
    assert most_common_word('a b b a') == 'a'
    assert most_common_word('   ') is None
    assert most_common_word('The the THE cat') == 'the'
    assert most_common_word('x  y   y') == 'y'
    assert most_common_word('b a a b') == 'b'
    print("all tests passed")
