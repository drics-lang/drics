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
    if isinstance(to, Person):
        return [f"{to.first.strip()} {to.last.strip()}"]
    if isinstance(to, Company):
        lines = [to.legal_name.strip()]
        if to.department is not None and to.department.strip():
            lines.append(f"Attn: {to.department.strip()}")
        return lines
    raise ValueError("unknown recipient type")


def _city_lines(address: Address, country: str) -> list[str]:
    city = address.city.strip()
    postcode = address.postcode.strip()
    if country == "GB":
        return [city.upper(), postcode]
    if country == "US":
        return [f"{city} {postcode}"]
    return [f"{postcode} {city}"]


def label_lines(parcel: Parcel) -> list[str]:
    address = parcel.address
    country = address.country.strip().upper()

    lines = _recipient_lines(parcel.to)
    lines.append(address.street.strip())
    lines.extend(_city_lines(address, country))
    if country != "DE":
        lines.append(country)
    return lines


if __name__ == "__main__":
    assert label_lines(Parcel(Person("Ada", "Lovelace"), Address("Main St 1", "Berlin", "10115", "DE"))) == ["Ada Lovelace", "Main St 1", "10115 Berlin"]
    assert label_lines(Parcel(Person("Alan", "Turing"), Address("1 Bletchley Rd", "Milton Keynes", "MK3 6EB", "GB"))) == ["Alan Turing", "1 Bletchley Rd", "MILTON KEYNES", "MK3 6EB", "GB"]
    assert label_lines(Parcel(Person("Marie", "Curie"), Address("Rue 5", "Lyon", "69001", "FR"))) == ["Marie Curie", "Rue 5", "69001 Lyon", "FR"]
    assert label_lines(Parcel(Company("Acme GmbH", "Sales"), Address("Hauptstr 2", "Köln", "50667", "DE"))) == ["Acme GmbH", "Attn: Sales", "Hauptstr 2", "50667 Köln"]
    assert label_lines(Parcel(Company("Acme Inc", None), Address("5 Main Ave", "Springfield", "62704", "US"))) == ["Acme Inc", "5 Main Ave", "Springfield 62704", "US"]
    assert label_lines(Parcel(Company("Acme Ltd", ""), Address("9 High St", "Leeds", "LS1 4AP", "GB"))) == ["Acme Ltd", "9 High St", "LEEDS", "LS1 4AP", "GB"]
    print("all tests passed")
