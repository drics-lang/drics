package main

import (
	"bytes"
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

type E struct {
	Path    string `json:"path"`
	Message string `json:"message"`
}

var checked, valid int
var idRe = regexp.MustCompile(`^[A-Z]{3}-[0-9]{4}$`)

func ptr(parts ...interface{}) string {
	var sb strings.Builder
	for _, p := range parts {
		s := fmt.Sprint(p)
		s = strings.ReplaceAll(s, "~", "~0")
		s = strings.ReplaceAll(s, "/", "~1")
		sb.WriteString("/" + s)
	}
	return sb.String()
}

func isInt(v interface{}) (int64, bool) {
	n, ok := v.(json.Number)
	if !ok || strings.ContainsAny(n.String(), ".eE") {
		return 0, false
	}
	i, err := n.Int64()
	return i, err == nil
}

func check(doc interface{}) []E {
	errs := []E{}
	add := func(p, m string) { errs = append(errs, E{p, m}) }
	m, ok := doc.(map[string]interface{})
	if !ok {
		return []E{{"", "must be an object"}}
	}
	for k := range m {
		if k != "id" && k != "email" && k != "items" && k != "coupon" {
			add(ptr(k), "unknown key")
		}
	}
	if v, has := m["id"]; !has {
		add("/id", "required")
	} else if s, ok := v.(string); !ok || !idRe.MatchString(s) {
		add("/id", "must look like ABC-1234")
	}
	if v, has := m["email"]; !has {
		add("/email", "required")
	} else if s, ok := v.(string); !ok || strings.Count(s, "@") != 1 || strings.HasPrefix(s, "@") || strings.HasSuffix(s, "@") {
		add("/email", "bad email")
	}
	if v, has := m["items"]; !has {
		add("/items", "required")
	} else if arr, ok := v.([]interface{}); !ok || len(arr) == 0 {
		add("/items", "must be a non-empty array")
	} else {
		for i, it := range arr {
			o, ok := it.(map[string]interface{})
			if !ok {
				add(ptr("items", i), "must be an object")
				continue
			}
			for k := range o {
				if k != "sku" && k != "qty" && k != "price" {
					add(ptr("items", i, k), "unknown key")
				}
			}
			if s, ok := o["sku"].(string); !ok || s == "" {
				add(ptr("items", i, "sku"), "non-empty string")
			}
			if q, ok := isInt(o["qty"]); !ok || q < 1 || q > 100 {
				add(ptr("items", i, "qty"), "integer 1..100")
			}
			if n, ok := o["price"].(json.Number); !ok {
				add(ptr("items", i, "price"), "number >= 0")
			} else if f, err := n.Float64(); err != nil || f < 0 {
				add(ptr("items", i, "price"), "number >= 0")
			}
		}
	}
	if v, has := m["coupon"]; has {
		if _, ok := v.(string); !ok && v != nil {
			add("/coupon", "string or null")
		}
	}
	sort.Slice(errs, func(i, j int) bool { return errs[i].Path < errs[j].Path })
	return errs
}

func app(method, target string, headers map[string]string, body []byte) Resp {
	u, err := url.ParseRequestURI(target)
	if err != nil {
		return jerr(404, "not found")
	}
	switch u.Path {
	case "/validate":
		if method != "POST" {
			return jerr(405, "method not allowed")
		}
		if !json.Valid(body) {
			return jerr(400, "bad json")
		}
		d := json.NewDecoder(bytes.NewReader(body))
		d.UseNumber()
		var doc interface{}
		d.Decode(&doc)
		errs := check(doc)
		checked++
		if len(errs) == 0 {
			valid++
		}
		return jresp(200, map[string]interface{}{"valid": len(errs) == 0, "errors": errs})
	case "/stats":
		if method != "GET" {
			return jerr(405, "method not allowed")
		}
		return jresp(200, map[string]int{"checked": checked, "valid": valid})
	}
	return jerr(404, "not found")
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
