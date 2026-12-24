import os
from dataclasses import dataclass


@dataclass
class ServerConf:
    host: str
    port: int
    workers: int
    debug: bool


def _digits(s: str) -> bool:
    return s != "" and all("0" <= c <= "9" for c in s)


def conf_from_env(prefix: str) -> ServerConf:
    host, port, workers, debug = "localhost", 8080, 4, False
    v = os.environ.get(prefix + "HOST")
    if v is not None:
        host = v.strip(" ")
        if host == "":
            raise ValueError("empty host")
    v = os.environ.get(prefix + "PORT")
    if v is not None:
        v = v.strip(" ")
        if not _digits(v):
            raise ValueError("bad port")
        port = int(v)
        if not 1 <= port <= 65535:
            raise ValueError("port out of range")
    v = os.environ.get(prefix + "WORKERS")
    if v is not None:
        v = v.strip(" ")
        if not _digits(v):
            raise ValueError("bad workers")
        workers = int(v)
        if not 1 <= workers <= 64:
            raise ValueError("workers out of range")
    v = os.environ.get(prefix + "DEBUG")
    if v is not None:
        v = v.strip(" ")
        if v in ("true", "1"):
            debug = True
        elif v in ("false", "0"):
            debug = False
        else:
            raise ValueError("bad debug")
    return ServerConf(host, port, workers, debug)
