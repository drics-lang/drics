def fizzbuzz(n: int) -> str:
    """Return the FizzBuzz string for a single integer n >= 1."""
    if n % 15 == 0:
        return "FizzBuzz"
    if n % 3 == 0:
        return "Fizz"
    if n % 5 == 0:
        return "Buzz"
    return str(n)


if __name__ == "__main__":
    assert fizzbuzz(1) == "1"
    assert fizzbuzz(3) == "Fizz"
    assert fizzbuzz(5) == "Buzz"
    assert fizzbuzz(7) == "7"
    assert fizzbuzz(15) == "FizzBuzz"
    assert fizzbuzz(30) == "FizzBuzz"
    assert fizzbuzz(98) == "98"
    assert fizzbuzz(99) == "Fizz"
    assert fizzbuzz(100) == "Buzz"
    print("All tests passed.")
