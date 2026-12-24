from dataclasses import dataclass


@dataclass
class Booking:
    start: int
    end: int


def add_booking(bookings: list[Booking], new: Booking) -> list[Booking]:
    if new.start >= new.end:
        raise ValueError("empty booking")
    for b in bookings:
        if b.start <= new.end and new.start <= b.end:
            raise ValueError(f"overlaps {b.start}-{b.end}")
    bookings.append(new)
    bookings.sort(key=lambda b: b.start)
    return bookings
