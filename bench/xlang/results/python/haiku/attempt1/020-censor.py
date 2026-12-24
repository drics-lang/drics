def censor(text: str, banned: list[str]) -> str:
    banned_set = {b.casefold() for b in banned}
    words = text.split(' ')
    result = []
    for word in words:
        if word.casefold() in banned_set:
            result.append('*' * len(word))
        else:
            result.append(word)
    return ' '.join(result)


if __name__ == "__main__":
    assert censor('this is bad', ['bad']) == 'this is ***'
    assert censor('Bad BAD bad', ['bad']) == '*** *** ***'
    assert censor('', ['x']) == ''
    assert censor('keep Things', ['things']) == 'keep ******'
    assert censor('nothing here', []) == 'nothing here'
    print("All tests passed.")
