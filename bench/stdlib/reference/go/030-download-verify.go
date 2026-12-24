package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"
)

var client = &http.Client{Timeout: 10 * time.Second}

func get(u string) (int, []byte) {
	resp, err := client.Get(u)
	if err != nil {
		return 0, nil
	}
	defer resp.Body.Close()
	b, err := io.ReadAll(resp.Body)
	if err != nil {
		return 0, nil
	}
	return resp.StatusCode, b
}

func main() {
	base, name, outdir := strings.TrimRight(os.Args[1], "/"), os.Args[2], os.Args[3]
	st, sums := get(base + "/files/" + name + ".sha256")
	if st != 200 {
		fmt.Fprintf(os.Stderr, "download failed: %d\n", st)
		os.Exit(1)
	}
	st, data := get(base + "/files/" + name)
	if st != 200 {
		fmt.Fprintf(os.Stderr, "download failed: %d\n", st)
		os.Exit(1)
	}
	want := string(sums)
	if len(want) > 64 {
		want = want[:64]
	}
	h := sha256.Sum256(data)
	if !regexp.MustCompile(`^[0-9A-Fa-f]{64}$`).MatchString(want) || hex.EncodeToString(h[:]) != strings.ToLower(want) {
		fmt.Fprintln(os.Stderr, "checksum mismatch")
		os.Exit(1)
	}
	if err := os.MkdirAll(outdir, 0o755); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	tmp := filepath.Join(outdir, "."+name+".part")
	if err := os.WriteFile(tmp, data, 0o644); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	if err := os.Rename(tmp, filepath.Join(outdir, name)); err != nil {
		os.Remove(tmp)
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Printf("saved %s/%s (%d bytes)\n", outdir, name, len(data))
}
