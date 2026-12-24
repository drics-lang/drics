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
    out: list[str] = []
    to = parcel.to
    if isinstance(to, Person):
        out.append(f"{to.first} {to.last}")
    else:
        out.append(to.legal_name)
        if to.department is not None:
            out.append("Attn: " + to.department)
    a = parcel.address
    out.append(a.street)
    if a.country == "GB":
        out += [a.city.upper(), a.postcode]
    elif a.country == "US":
        out.append(f"{a.city} {a.postcode}")
    else:
        out.append(f"{a.postcode} {a.city}")
    if a.country != "DE":
        out.append(a.country)
    return out
