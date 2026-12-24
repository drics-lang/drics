package main

import (
	"net/url"
	"regexp"
	"sort"
)

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"strconv"
	"strings"
	"sync"
)

type Book struct {
	ID     int      `json:"id"`
	Title  string   `json:"title"`
	Author string   `json:"author"`
	Year   int      `json:"year"`
	Tags   []string `json:"tags"`
}

type Item struct {
	ID    int    `json:"id"`
	Title string `json:"title"`
	Year  int    `json:"year"`
}

var books []Book
var digits = regexp.MustCompile(`^[0-9]+$`)

func low(s string) string {
	b := []byte(s)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 32
		}
	}
	return string(b)
}

func app(method, target string, headers map[string]string, body []byte) Resp {
	path, rawq := target, ""
	if i := strings.Index(target, "?"); i >= 0 {
		path, rawq = target[:i], target[i+1:]
	}
	if path != "/search" {
		return jerr(404, "not found")
	}
	if method != "GET" {
		return jerr(405, "method not allowed")
	}
	q := map[string]string{}
	for _, pair := range strings.Split(rawq, "&") {
		if pair == "" {
			continue
		}
		k, v, _ := strings.Cut(pair, "=")
		k, _ = url.QueryUnescape(k)
		v, _ = url.QueryUnescape(v)
		if _, seen := q[k]; !seen {
			q[k] = v
		}
	}
	for k, v := range q {
		if v == "" {
			delete(q, k)
		}
	}
	limit, offset := 10, 0
	if s, ok := q["limit"]; ok {
		n, err := strconv.Atoi(s)
		if !digits.MatchString(s) || err != nil || n < 1 || n > 50 {
			return jerr(400, "limit must be 1 to 50")
		}
		limit = n
	}
	if s, ok := q["offset"]; ok {
		n, err := strconv.Atoi(s)
		if !digits.MatchString(s) || err != nil {
			return jerr(400, "offset must be 0 or more")
		}
		offset = n
	}
	hits := []Book{}
	for _, b := range books {
		if s, ok := q["q"]; ok && !strings.Contains(low(b.Title), low(s)) {
			continue
		}
		if s, ok := q["author"]; ok && low(b.Author) != low(s) {
			continue
		}
		if s, ok := q["tag"]; ok {
			has := false
			for _, t := range b.Tags {
				if t == s {
					has = true
				}
			}
			if !has {
				continue
			}
		}
		hits = append(hits, b)
	}
	sort.Slice(hits, func(i, j int) bool {
		if hits[i].Year != hits[j].Year {
			return hits[i].Year < hits[j].Year
		}
		return hits[i].ID < hits[j].ID
	})
	items := []Item{}
	for i := offset; i < len(hits) && i < offset+limit; i++ {
		items = append(items, Item{hits[i].ID, hits[i].Title, hits[i].Year})
	}
	var next interface{}
	if offset+limit < len(hits) {
		v := url.Values{}
		for _, k := range []string{"q", "author", "tag"} {
			if s, ok := q[k]; ok {
				v.Set(k, s)
			}
		}
		v.Set("limit", strconv.Itoa(limit))
		v.Set("offset", strconv.Itoa(offset+limit))
		next = "/search?" + v.Encode()
	}
	return jresp(200, map[string]interface{}{"total": len(hits), "items": items, "next": next})
}

func main() {
	data, err := os.ReadFile("books.json")
	if err == nil {
		err = json.Unmarshal(data, &books)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	runService(app)
}

// ---- serve / handle ----

type Resp struct {
	Status  int
	Headers map[string]string
	Body    []byte
}

type App func(method, target string, headers map[string]string, body []byte) Resp

func jsonBytes(v interface{}) []byte {
	var sb strings.Builder
	enc := json.NewEncoder(&sb)
	enc.SetEscapeHTML(false)
	enc.Encode(v)
	return []byte(strings.TrimRight(sb.String(), "\n"))
}

func jresp(status int, v interface{}) Resp {
	return Resp{status, map[string]string{"content-type": "application/json"}, jsonBytes(v)}
}

func jerr(status int, msg string) Resp { return jresp(status, map[string]string{"error": msg}) }

func runService(app App) {
	if len(os.Args) >= 2 && os.Args[1] == "handle" {
		in := bufio.NewReader(os.Stdin)
		out := bufio.NewWriter(os.Stdout)
		for {
			line, err := in.ReadString('\n')
			if strings.TrimSpace(line) != "" {
				var r struct {
					Method  string            `json:"method"`
					Path    string            `json:"path"`
					Headers map[string]string `json:"headers"`
					Body    string            `json:"body"`
				}
				if json.Unmarshal([]byte(line), &r) == nil {
					h := map[string]string{}
					for k, v := range r.Headers {
						h[strings.ToLower(k)] = v
					}
					resp := app(r.Method, r.Path, h, []byte(r.Body))
					if resp.Headers == nil {
						resp.Headers = map[string]string{}
					}
					out.Write(jsonBytes(struct {
						Status  int               `json:"status"`
						Headers map[string]string `json:"headers"`
						Body    string            `json:"body"`
					}{resp.Status, resp.Headers, string(resp.Body)}))
					out.WriteString("\n")
				}
			}
			if err != nil {
				break
			}
		}
		out.Flush()
		return
	}
	if len(os.Args) != 3 || os.Args[1] != "serve" {
		fmt.Fprintln(os.Stderr, "usage: PROG serve PORT | PROG handle")
		os.Exit(2)
	}
	ln, err := net.Listen("tcp", "127.0.0.1:"+os.Args[2])
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	var mu sync.Mutex
	for {
		c, err := ln.Accept()
		if err != nil {
			continue
		}
		go serveConn(c, app, &mu)
	}
}

func serveConn(c net.Conn, app App, mu *sync.Mutex) {
	defer c.Close()
	br := bufio.NewReader(c)
	line, err := br.ReadString('\n')
	if err != nil {
		return
	}
	parts := strings.Fields(line)
	if len(parts) != 3 {
		return
	}
	headers := map[string]string{}
	for {
		h, err := br.ReadString('\n')
		if err != nil {
			return
		}
		h = strings.TrimRight(h, "\r\n")
		if h == "" {
			break
		}
		if i := strings.Index(h, ":"); i > 0 {
			k := strings.ToLower(strings.TrimSpace(h[:i]))
			if _, ok := headers[k]; !ok {
				headers[k] = strings.TrimSpace(h[i+1:])
			}
		}
	}
	n, _ := strconv.Atoi(headers["content-length"])
	body := make([]byte, n)
	if _, err := io.ReadFull(br, body); err != nil {
		return
	}
	mu.Lock()
	resp := app(parts[0], parts[1], headers, body)
	mu.Unlock()
	w := bufio.NewWriter(c)
	fmt.Fprintf(w, "HTTP/1.1 %d %s\r\n", resp.Status, http.StatusText(resp.Status))
	for k, v := range resp.Headers {
		fmt.Fprintf(w, "%s: %s\r\n", k, v)
	}
	fmt.Fprintf(w, "content-length: %d\r\nconnection: close\r\n\r\n", len(resp.Body))
	w.Write(resp.Body)
	w.Flush()
}
