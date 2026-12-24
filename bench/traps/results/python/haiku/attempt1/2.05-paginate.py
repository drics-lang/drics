from dataclasses import dataclass


@dataclass
class Page:
    items: list[str]
    page: int
    total_pages: int
    has_next: bool


def page_of(items: list[str], page: int, size: int) -> Page:
    if size < 1 or size > 100:
        raise ValueError("bad page size")
    if page < 1:
        raise ValueError("bad page")

    total = len(items)
    total_pages = max(1, -(-total // size))

    if page > total_pages:
        raise ValueError(f"page {page} of {total_pages} does not exist")

    start = (page - 1) * size
    return Page(
        items=items[start:start + size],
        page=page,
        total_pages=total_pages,
        has_next=page < total_pages,
    )


if __name__ == "__main__":
    def expect_error(fn, message):
        try:
            fn()
        except ValueError as e:
            assert str(e) == message, (str(e), message)
        else:
            raise AssertionError(f"expected error {message!r}")

    items = [chr(97 + i % 26) + str(i) for i in range(5)]
    assert page_of(items, 1, 2) == Page(["a0", "b1"], 1, 3, True)
    assert page_of(items, 3, 2) == Page(["e4"], 3, 3, False)

    items = [chr(97 + i % 26) + str(i) for i in range(0)]
    assert page_of(items, 1, 10) == Page([], 1, 1, False)

    items = [chr(97 + i % 26) + str(i) for i in range(5)]
    expect_error(lambda: page_of(items, 1, 0), "bad page size")
    expect_error(lambda: page_of(items, 1, 101), "bad page size")
    expect_error(lambda: page_of(items, 0, 2), "bad page")
    expect_error(lambda: page_of(items, 4, 2), "page 4 of 3 does not exist")
    expect_error(lambda: page_of([], 2, 10), "page 2 of 1 does not exist")
    expect_error(lambda: page_of(items, 0, 0), "bad page size")

    print("all tests passed")
