# Tools

You can read and edit files. The only command you can run is the test suite:

    python3 -I -m unittest discover -s tests -t .

Bash commands that start with `python3 -I -m unittest` are allowed, such as
`python3 -I -m unittest discover -s tests -t . -k discount` or
`python3 -I -m unittest tests.test_pricing -v`; every other command is refused. The tests run
in this folder with the standard library only. The environment variables SHOP_* are not set.
