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
    total = max(1, -(-len(items) // size))
    if page > total:
        raise ValueError(f"page {page} of {total} does not exist")
    return Page(items[(page - 1) * size: page * size], page, total, page < total)
