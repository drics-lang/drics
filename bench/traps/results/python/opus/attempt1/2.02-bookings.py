from dataclasses import dataclass


@dataclass
class Booking:
    start: int
    end: int


def add_booking(bookings: list[Booking], new: Booking) -> list[Booking]:
    if new.start >= new.end:
        raise ValueError("empty booking")

    # Skip every booking that ends at or before the start of the new one.
    # Ends are increasing because the list is sorted and free of overlaps.
    index = 0
    while index < len(bookings) and bookings[index].end <= new.start:
        index += 1

    # The first remaining booking is the only candidate for the first overlap.
    if index < len(bookings) and bookings[index].start < new.end:
        hit = bookings[index]
        raise ValueError(f"overlaps {hit.start}-{hit.end}")

    return bookings[:index] + [new] + bookings[index:]


if __name__ == "__main__":
    def error_of(bookings, new):
        try:
            add_booking(bookings, new)
        except ValueError as e:
            return str(e)
        return None

    bs = [Booking(10, 20), Booking(30, 40), Booking(50, 60)]
    original = list(bs)

    assert add_booking(bs, Booking(20, 30)) == [
        Booking(10, 20), Booking(20, 30), Booking(30, 40), Booking(50, 60)
    ]
    assert add_booking(bs, Booking(0, 10))[0] == Booking(0, 10)
    assert add_booking(bs, Booking(60, 70))[-1] == Booking(60, 70)
    assert add_booking([], Booking(1, 2)) == [Booking(1, 2)]
    assert error_of(bs, Booking(15, 25)) == "overlaps 10-20"
    assert error_of(bs, Booking(25, 55)) == "overlaps 30-40"
    assert error_of(bs, Booking(32, 35)) == "overlaps 30-40"
    assert error_of(bs, Booking(0, 100)) == "overlaps 10-20"
    assert error_of([], Booking(5, 5)) == "empty booking"
    assert error_of(bs, Booking(15, 12)) == "empty booking"
    assert bs == original
    print("ok")
