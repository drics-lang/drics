def next_greater(xs: list[int]) -> list[int]:
    out = [-1] * len(xs)
    st = []
    for j, x in enumerate(xs):
        while st and xs[st[-1]] < x:
            out[st.pop()] = j
        st.append(j)
    return out
