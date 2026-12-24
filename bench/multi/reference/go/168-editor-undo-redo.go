package main

import (
	"fmt"
	"strconv"
	"strings"
)

type Editor struct {
	text       string
	cursor     int
	undo_depth int
	redo_depth int
}

type snapshot struct {
	text   string
	cursor int
}

func count(s string) (int, bool) {
	if len(s) < 1 || len(s) > 6 {
		return 0, false
	}
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return 0, false
		}
	}
	n, _ := strconv.Atoi(s)
	return n, true
}

func run_editor(commands []string) (Editor, error) {
	text, cur := "", 0
	var undo, redo []snapshot
	lastType := false
	for i, c := range commands {
		thisType := false
		word, arg, hasArg := strings.Cut(c, " ")
		n, numOK := count(arg)
		switch {
		case word == "type" && hasArg && arg != "":
			if !lastType {
				undo = append(undo, snapshot{text, cur})
			}
			redo = nil
			text = text[:cur] + arg + text[cur:]
			cur += len(arg)
			thisType = true
		case hasArg && numOK && word == "left":
			cur = max(0, cur-n)
		case hasArg && numOK && word == "right":
			cur = min(len(text), cur+n)
		case hasArg && numOK && word == "backspace":
			a := max(0, cur-n)
			if a < cur {
				undo = append(undo, snapshot{text, cur})
				redo = nil
				text, cur = text[:a]+text[cur:], a
			}
		case hasArg && numOK && word == "delete":
			b := min(len(text), cur+n)
			if b > cur {
				undo = append(undo, snapshot{text, cur})
				redo = nil
				text = text[:cur] + text[b:]
			}
		case c == "home":
			cur = 0
		case c == "end":
			cur = len(text)
		case c == "undo":
			if len(undo) > 0 {
				redo = append(redo, snapshot{text, cur})
				s := undo[len(undo)-1]
				undo = undo[:len(undo)-1]
				text, cur = s.text, s.cursor
			}
		case c == "redo":
			if len(redo) > 0 {
				undo = append(undo, snapshot{text, cur})
				s := redo[len(redo)-1]
				redo = redo[:len(redo)-1]
				text, cur = s.text, s.cursor
			}
		default:
			return Editor{}, fmt.Errorf("command %d: bad command", i+1)
		}
		lastType = thisType
	}
	return Editor{text, cur, len(undo), len(redo)}, nil
}
