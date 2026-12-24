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


def label_lines(parcel: Parcel) -> list[str]:
    match parcel.to:
        case Person(first=first, last=last):
            lines = [f"{first} {last}"]
        case Company(legal_name=name, department=department):
            lines = [name]
            if department is not None:
                lines.append(f"Attn: {department}")

    address = parcel.address
    lines.append(address.street)

    match address.country:
        case "GB":
            lines += [address.city.upper(), address.postcode]
        case "US":
            lines.append(f"{address.city} {address.postcode}")
        case _:
            lines.append(f"{address.postcode} {address.city}")

    if address.country != "DE":
        lines.append(address.country)

    return lines
