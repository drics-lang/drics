def fizzbuzz(n: int) -> str:
    """Return the FizzBuzz string for a single integer n >= 1."""
    if n % 15 == 0:
        return "FizzBuzz"
    if n % 3 == 0:
        return "Fizz"
    if n % 5 == 0:
        return "Buzz"
    return str(n)
