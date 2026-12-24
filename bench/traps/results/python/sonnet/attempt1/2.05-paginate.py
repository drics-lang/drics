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
    total_pages = max(1, (len(items) + size - 1) // size)
    if page > total_pages:
        raise ValueError(f"page {page} of {total_pages} does not exist")
    start = (page - 1) * size
    return Page(items[start:start + size], page, total_pages, page < total_pages)
