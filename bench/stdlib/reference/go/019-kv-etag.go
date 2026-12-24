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

type entry struct {
	v   int
	val string
}

var store = map[string]entry{}
var keyRe = regexp.MustCompile(`^[A-Za-z0-9_-]{1,64}$`)

func app(method, target string, headers map[string]string, body []byte) Resp {
	u, err := url.ParseRequestURI(target)
	if err != nil {
		return jerr(404, "not found")
	}
	path := u.Path
	if path == "/kv" {
		if method != "GET" {
			return jerr(405, "method not allowed")
		}
		keys := []string{}
		for k := range store {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		return jresp(200, map[string]interface{}{"keys": keys})
	}
	if !strings.HasPrefix(path, "/kv/") {
		return jerr(404, "not found")
	}
	key := path[4:]
	if method != "GET" && method != "PUT" && method != "DELETE" {
		return jerr(405, "method not allowed")
	}
	if !keyRe.MatchString(key) {
		return jerr(400, "bad key")
	}
	cur, exists := store[key]
	etag := fmt.Sprintf("\"v%d\"", cur.v)
	if method == "GET" {
		if !exists {
			return jerr(404, "no such key")
		}
		if headers["if-none-match"] == etag {
			return Resp{304, map[string]string{"etag": etag}, nil}
		}
		return Resp{200, map[string]string{"content-type": "text/plain; charset=utf-8", "etag": etag}, []byte(cur.val)}
	}
	if method == "DELETE" && !exists {
		return jerr(404, "no such key")
	}
	if im, has := headers["if-match"]; has && (!exists || im != etag) {
		return jerr(412, "etag does not match")
	}
	if method == "DELETE" {
		delete(store, key)
		return Resp{204, map[string]string{}, nil}
	}
	if headers["if-none-match"] == "*" && exists {
		return jerr(412, "key exists")
	}
	v := cur.v + 1
	status := 200
	if !exists {
		v, status = 1, 201
	}
	store[key] = entry{v, string(body)}
	r := jresp(status, map[string]interface{}{"key": key, "version": v})
	r.Headers["etag"] = fmt.Sprintf("\"v%d\"", v)
	return r
}

func main() { runService(app) }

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
