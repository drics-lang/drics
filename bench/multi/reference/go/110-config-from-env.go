package main

import (
	"errors"
	"os"
	"strconv"
	"strings"
)

type ServerConf struct {
	host    string
	port    int
	workers int
	debug   bool
}

func allDigits(s string) bool {
	if s == "" {
		return false
	}
	for _, c := range s {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}

func numberVar(name string, fallback, lo, hi int, what string) (int, error) {
	raw, ok := os.LookupEnv(name)
	if !ok {
		return fallback, nil
	}
	v := strings.Trim(raw, " ")
	if !allDigits(v) {
		return 0, errors.New("bad " + what)
	}
	n, err := strconv.Atoi(v)
	if err != nil {
		return 0, errors.New("bad " + what)
	}
	if n < lo || n > hi {
		return 0, errors.New(what + " out of range")
	}
	return n, nil
}

func conf_from_env(prefix string) (ServerConf, error) {
	c := ServerConf{host: "localhost", port: 8080, workers: 4}
	if v, ok := os.LookupEnv(prefix + "HOST"); ok {
		c.host = strings.Trim(v, " ")
		if c.host == "" {
			return ServerConf{}, errors.New("empty host")
		}
	}
	var err error
	if c.port, err = numberVar(prefix+"PORT", 8080, 1, 65535, "port"); err != nil {
		return ServerConf{}, err
	}
	if c.workers, err = numberVar(prefix+"WORKERS", 4, 1, 64, "workers"); err != nil {
		return ServerConf{}, err
	}
	if v, ok := os.LookupEnv(prefix + "DEBUG"); ok {
		switch strings.Trim(v, " ") {
		case "true", "1":
			c.debug = true
		case "false", "0":
			c.debug = false
		default:
			return ServerConf{}, errors.New("bad debug")
		}
	}
	return c, nil
}
