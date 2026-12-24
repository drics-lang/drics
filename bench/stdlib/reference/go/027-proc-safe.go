package main

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"strings"
)

func main() {
	tool, list := os.Args[1], os.Args[2]
	data, err := os.ReadFile(list)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	var names []string
	for _, l := range strings.Split(string(data), "\n") {
		if l != "" {
			names = append(names, l)
		}
	}
	errs := 0
	for _, name := range names {
		cmd := exec.Command(tool, "--stat", "--", name)
		cmd.Env = []string{"MODE=bench"}
		out, err := cmd.Output()
		var ee *exec.ExitError
		switch {
		case err == nil:
			fmt.Println(strings.TrimRight(string(out), "\n"))
		case errors.As(err, &ee):
			fmt.Printf("%s: error (exit %d)\n", name, ee.ExitCode())
			errs++
		default:
			fmt.Fprintln(os.Stderr, "cannot run tool:", err)
			os.Exit(1)
		}
	}
	fmt.Printf("checked %d names, %d errors\n", len(names), errs)
	if errs > 0 {
		os.Exit(1)
	}
}
