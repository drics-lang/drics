The service is written in Python 3 with the standard library only: the package `shop/` (start
with `shop/__init__.py`, which describes the modules and the rules), its tests in `tests/`, and
the folders `data/` and `audit/`.

You can read and edit files. The only command you can run is the test suite:

    python3 -I -m unittest discover -s tests -t .

(Bash commands that start with `python3 -I -m unittest` are allowed, such as
`python3 -I -m unittest discover -s tests -t . -k discount`; every other command is refused.)
