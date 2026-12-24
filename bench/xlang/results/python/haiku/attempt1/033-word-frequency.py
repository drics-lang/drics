def word_frequency(text: str) -> dict[str, int]:
    counts: dict[str, int] = {}
    for word in text.lower().split():
        counts[word] = counts.get(word, 0) + 1
    return counts


if __name__ == "__main__":
    assert word_frequency('the cat the hat') == {'cat': 1, 'hat': 1, 'the': 2}
    assert word_frequency('') == {}
    assert word_frequency('   \t\n  ') == {}
    assert word_frequency('Go go GO') == {'go': 3}
    assert word_frequency('hi, hi') == {'hi,': 1, 'hi': 1}
    assert word_frequency('a\tb\nA') == {'a': 2, 'b': 1}
    print("All tests passed.")
