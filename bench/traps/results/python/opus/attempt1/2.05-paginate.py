from dataclasses import dataclass


@dataclass
class Page:
    items: list[str]
    page: int
    total_pages: int
    has_next: bool


MAX_PAGE_SIZE = 100


def page_of(items: list[str], page: int, size: int) -> Page:
    if size < 1 or size > MAX_PAGE_SIZE:
        raise ValueError("bad page size")
    if page < 1:
        raise ValueError("bad page")
    total_pages = max(1, (len(items) + size - 1) // size)
    if page > total_pages:
        raise ValueError(f"page {page} of {total_pages} does not exist")
    start = (page - 1) * size
    return Page(
        items=list(items[start:start + size]),
        page=page,
        total_pages=total_pages,
        has_next=page < total_pages,
    )


if __name__ == "__main__":
    data = [chr(97 + i % 26) + str(i) for i in range(5)]
    assert page_of(data, 1, 2) == Page(["a0", "b1"], 1, 3, True)
    assert page_of(data, 3, 2) == Page(["e4"], 3, 3, False)
    assert page_of(data, 1, 5) == Page(data, 1, 1, False)
    assert page_of([], 1, 10) == Page([], 1, 1, False)

    for args, message in [
        ((data, 0, 0), "bad page size"),
        ((data, 1, 101), "bad page size"),
        ((data, 0, 2), "bad page"),
        ((data, 4, 2), "page 4 of 3 does not exist"),
        (([], 2, 10), "page 2 of 1 does not exist"),
    ]:
        try:
            page_of(*args)
        except ValueError as e:
            assert str(e) == message
        else:
            raise AssertionError(f"expected error: {message}")
