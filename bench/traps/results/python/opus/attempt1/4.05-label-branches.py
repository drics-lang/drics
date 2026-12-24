from dataclasses import dataclass


@dataclass
class Person:
    first: str
    last: str


@dataclass
class Company:
    legal_name: str
    department: str | None


Recipient = Person | Company


@dataclass
class Address:
    street: str
    city: str
    postcode: str
    country: str


@dataclass
class Parcel:
    to: Recipient
    address: Address


def _recipient_lines(to: Recipient) -> list[str]:
    match to:
        case Person(first=first, last=last):
            return [f"{first} {last}"]
        case Company(legal_name=legal_name, department=None):
            return [legal_name]
        case Company(legal_name=legal_name, department=department):
            return [legal_name, f"Attn: {department}"]
        case _:
            raise TypeError(f"unexpected recipient: {to!r}")


def _city_lines(address: Address) -> list[str]:
    match address.country:
        case "GB":
            return [address.city.upper(), address.postcode]
        case "US":
            return [f"{address.city} {address.postcode}"]
        case _:
            return [f"{address.postcode} {address.city}"]


def label_lines(parcel: Parcel) -> list[str]:
    address = parcel.address
    lines = [
        *_recipient_lines(parcel.to),
        address.street,
        *_city_lines(address),
    ]
    # The warehouse is in Germany, so domestic labels leave the country out.
    if address.country != "DE":
        lines.append(address.country)
    return lines


if __name__ == "__main__":
    assert label_lines(
        Parcel(Person("Ada", "Lovelace"), Address("Main St 1", "Berlin", "10115", "DE"))
    ) == ["Ada Lovelace", "Main St 1", "10115 Berlin"]
    assert label_lines(
        Parcel(
            Person("Alan", "Turing"),
            Address("1 Bletchley Rd", "Milton Keynes", "MK3 6EB", "GB"),
        )
    ) == ["Alan Turing", "1 Bletchley Rd", "MILTON KEYNES", "MK3 6EB", "GB"]
    assert label_lines(
        Parcel(Person("Marie", "Curie"), Address("Rue 5", "Lyon", "69001", "FR"))
    ) == ["Marie Curie", "Rue 5", "69001 Lyon", "FR"]
    assert label_lines(
        Parcel(
            Company("Acme Inc", "Returns"),
            Address("5 Elm St", "Springfield", "62701", "US"),
        )
    ) == ["Acme Inc", "Attn: Returns", "5 Elm St", "Springfield 62701", "US"]
    assert label_lines(
        Parcel(Company("Foo GmbH", None), Address("Weg 2", "Hamburg", "20095", "DE"))
    ) == ["Foo GmbH", "Weg 2", "20095 Hamburg"]
    print("ok")
