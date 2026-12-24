package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/csv"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"strings"
	"time"
)

func main() {
	base, path := strings.TrimRight(os.Args[1], "/"), os.Args[2]
	token := os.Getenv("API_TOKEN")
	if token == "" {
		fmt.Fprintln(os.Stderr, "API_TOKEN is not set")
		os.Exit(1)
	}
	f, err := os.Open(path)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	r := csv.NewReader(f)
	r.FieldsPerRecord = -1
	rows, err := r.ReadAll()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	client := &http.Client{Timeout: 10 * time.Second}
	created, existing, rejected, failed := 0, 0, 0, 0
	for _, row := range rows[1:] {
		if len(row) != 3 {
			continue
		}
		name, email, plan := row[0], row[1], row[2]
		var buf bytes.Buffer
		enc := json.NewEncoder(&buf)
		enc.SetEscapeHTML(false)
		enc.Encode(struct {
			Name  string `json:"name"`
			Email string `json:"email"`
			Plan  string `json:"plan"`
		}{name, email, plan})
		req, _ := http.NewRequest("POST", base+"/users", &buf)
		h := sha256.Sum256([]byte(strings.ToLower(email)))
		req.Header.Set("content-type", "application/json")
		req.Header.Set("authorization", "Bearer "+token)
		req.Header.Set("idempotency-key", hex.EncodeToString(h[:]))
		resp, err := client.Do(req)
		status := 0
		var res struct {
			ID    int64  `json:"id"`
			Error string `json:"error"`
		}
		if err == nil {
			body, _ := io.ReadAll(resp.Body)
			resp.Body.Close()
			status = resp.StatusCode
			json.Unmarshal(body, &res)
		}
		switch status {
		case 201:
			fmt.Printf("created %s id=%d\n", email, res.ID)
			created++
		case 409:
			fmt.Printf("exists %s id=%d\n", email, res.ID)
			existing++
		case 422:
			fmt.Printf("rejected %s: %s\n", email, res.Error)
			rejected++
		default:
			if status == 0 {
				fmt.Printf("failed %s: error\n", email)
			} else {
				fmt.Printf("failed %s: %d\n", email, status)
			}
			failed++
		}
		if failed > 0 {
			break
		}
	}
	fmt.Printf("created %d, existing %d, rejected %d, failed %d\n", created, existing, rejected, failed)
	if rejected+failed > 0 {
		os.Exit(1)
	}
}
