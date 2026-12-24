package main

import (
	"crypto/sha256"
	"encoding/hex"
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

type link struct {
	Code   string `json:"code"`
	URL    string `json:"url"`
	Visits int    `json:"visits"`
}

var links = map[string]*link{}
var urlRe = regexp.MustCompile(`(?s)^https?://[^/?#]+`)
var pathRe = regexp.MustCompile(`^/(r|links)/([^/]*)$`)

func app(method, target string, headers map[string]string, body []byte) Resp {
	u, err := url.ParseRequestURI(target)
	if err != nil {
		return jerr(404, "not found")
	}
	if u.Path == "/links" {
		if method == "GET" {
			ls := []*link{}
			for _, l := range links {
				ls = append(ls, l)
			}
			sort.Slice(ls, func(i, j int) bool {
				if ls[i].Visits != ls[j].Visits {
					return ls[i].Visits > ls[j].Visits
				}
				return ls[i].Code < ls[j].Code
			})
			return jresp(200, map[string]interface{}{"links": ls})
		}
		if method != "POST" {
			return jerr(405, "method not allowed")
		}
		var v map[string]interface{}
		if json.Unmarshal(body, &v) != nil || v == nil {
			return jerr(400, "bad json")
		}
		s, ok := v["url"].(string)
		if !ok || !urlRe.MatchString(s) || strings.ContainsAny(s, " \t\r\n") {
			return jerr(400, "bad url")
		}
		h := sha256.Sum256([]byte(s))
		c := hex.EncodeToString(h[:])[:8]
		status := 200
		if links[c] == nil {
			links[c] = &link{c, s, 0}
			status = 201
		}
		return jresp(status, map[string]string{"code": c, "url": s, "short": "/r/" + c})
	}
	m := pathRe.FindStringSubmatch(u.Path)
	if m == nil {
		return jerr(404, "not found")
	}
	if method != "GET" {
		return jerr(405, "method not allowed")
	}
	l := links[m[2]]
	if l == nil {
		return jerr(404, "no such link")
	}
	if m[1] == "r" {
		l.Visits++
		return Resp{302, map[string]string{"location": l.URL}, nil}
	}
	return jresp(200, l)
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
