package main

import (
	"fmt"
	"strings"
)

type Policy struct {
	max_attempts int
	base_delay   int
	max_delay    int
	budget       int
}

func retry_calls(call func(int) (string, error), policy Policy) ([]string, error) {
	if policy.max_attempts < 1 || policy.base_delay < 0 || policy.max_delay < 0 || policy.budget < 0 {
		panic("precondition failed")
	}
	log := []string{}
	waited := 0
	next := policy.base_delay
	for k := 1; ; k++ {
		v, err := call(k)
		if err == nil {
			log = append(log, fmt.Sprintf("attempt %d: ok %s", k, v), fmt.Sprintf("waited %d ms", waited))
			return log, nil
		}
		m := err.Error()
		if strings.HasPrefix(m, "fatal:") {
			return nil, fmt.Errorf("fatal at attempt %d: %s", k, m)
		}
		if k == policy.max_attempts {
			return nil, fmt.Errorf("gave up after %d attempts: %s", k, m)
		}
		d := min(next, policy.max_delay)
		if waited+d > policy.budget {
			return nil, fmt.Errorf("budget exceeded at attempt %d: %s", k, m)
		}
		log = append(log, fmt.Sprintf("attempt %d: failed %s, retry in %d ms", k, m, d))
		waited += d
		if next < policy.max_delay {
			next *= 2
		}
	}
}
