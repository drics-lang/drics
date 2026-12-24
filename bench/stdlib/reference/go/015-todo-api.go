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

type Todo struct {
	ID    int    `json:"id"`
	Title string `json:"title"`
	Done  bool   `json:"done"`
}

var todos = map[int]Todo{}
var nextID = 1

func parseObj(body []byte) map[string]interface{} {
	var v interface{}
	if json.Unmarshal(body, &v) != nil {
		return nil
	}
	m, _ := v.(map[string]interface{})
	return m
}

func app(method, target string, headers map[string]string, body []byte) Resp {
	u, err := url.ParseRequestURI(target)
	if err != nil {
		return jerr(404, "not found")
	}
	if u.Path == "/todos" {
		switch method {
		case "GET":
			ids := []int{}
			for id := range todos {
				ids = append(ids, id)
			}
			sort.Ints(ids)
			q := u.Query()
			out := []Todo{}
			for _, id := range ids {
				t := todos[id]
				if q.Has("done") {
					d := q.Get("done")
					if d != "true" && d != "false" {
						return jerr(400, "done must be true or false")
					}
					if t.Done != (d == "true") {
						continue
					}
				}
				out = append(out, t)
			}
			return jresp(200, out)
		case "POST":
			o := parseObj(body)
			if o == nil {
				return jerr(400, "body must be a JSON object")
			}
			title, ok := o["title"].(string)
			done := false
			if d, has := o["done"]; has {
				b, isb := d.(bool)
				if !isb {
					return jerr(400, "bad done")
				}
				done = b
			}
			if !ok || strings.TrimSpace(title) == "" {
				return jerr(400, "bad title")
			}
			t := Todo{nextID, strings.TrimSpace(title), done}
			todos[nextID] = t
			nextID++
			return jresp(201, t)
		}
		return jerr(405, "method not allowed")
	}
	m := regexp.MustCompile(`^/todos/([^/]+)$`).FindStringSubmatch(u.Path)
	if m == nil {
		return jerr(404, "not found")
	}
	if method != "GET" && method != "PATCH" && method != "DELETE" {
		return jerr(405, "method not allowed")
	}
	id := -1
	if regexp.MustCompile(`^[0-9]+$`).MatchString(m[1]) {
		id, _ = strconv.Atoi(m[1])
	}
	t, ok := todos[id]
	if !ok {
		return jerr(404, "no such todo")
	}
	switch method {
	case "GET":
		return jresp(200, t)
	case "DELETE":
		delete(todos, id)
		return Resp{204, map[string]string{}, nil}
	}
	o := parseObj(body)
	if o == nil {
		return jerr(400, "body must be a JSON object")
	}
	if v, has := o["title"]; has {
		s, isS := v.(string)
		if !isS || strings.TrimSpace(s) == "" {
			return jerr(400, "bad title")
		}
		t.Title = strings.TrimSpace(s)
	}
	if v, has := o["done"]; has {
		b, isB := v.(bool)
		if !isB {
			return jerr(400, "bad done")
		}
		t.Done = b
	}
	todos[id] = t
	return jresp(200, t)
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
