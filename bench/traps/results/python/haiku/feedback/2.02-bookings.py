from dataclasses import dataclass


@dataclass
class Booking:
    start: int
    end: int


def _overlaps(a: Booking, b: Booking) -> bool:
    return a.start < b.end and b.start < a.end


def add_booking(bookings: list[Booking], new: Booking) -> list[Booking]:
    if not new.start < new.end:
        raise ValueError("empty booking")
    for b in bookings:
        if _overlaps(new, b):
            raise ValueError(f"overlaps {b.start}-{b.end}")
    result = list(bookings)
    result.append(new)
    result.sort(key=lambda b: b.start)
    return result


if __name__ == "__main__":
    def raises(fn, message):
        try:
            fn()
        except ValueError as e:
            return str(e) == message
        return False

    bs = [Booking(10, 20), Booking(30, 40), Booking(50, 60)]
    assert add_booking(bs, Booking(20, 30)) == [
        Booking(10, 20), Booking(20, 30), Booking(30, 40), Booking(50, 60)
    ]
    assert bs == [Booking(10, 20), Booking(30, 40), Booking(50, 60)]

    bs = [Booking(10, 20), Booking(30, 40), Booking(50, 60)]
    assert raises(lambda: add_booking(bs, Booking(15, 25)), "overlaps 10-20")

    bs = []
    assert raises(lambda: add_booking(bs, Booking(5, 5)), "empty booking")

    bs = [Booking(10, 20)]
    assert raises(lambda: add_booking(bs, Booking(20, 10)), "empty booking")

    print("all tests passed")
