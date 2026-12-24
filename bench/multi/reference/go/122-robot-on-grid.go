package main

import (
	"fmt"
	"strings"
)

type Pos struct {
	x int
	y int
}

type RobotEnd struct {
	x       int
	y       int
	heading Heading
	blocked int
}

type Heading int

const (
	North Heading = iota
	East
	South
	West
)

func run_robot(width int, height int, obstacles []Pos, commands string) (RobotEnd, error) {
	for i, c := range []rune(commands) {
		if !strings.ContainsRune("LRFB", c) {
			return RobotEnd{}, fmt.Errorf("bad command %c at %d", c, i)
		}
	}
	walls := map[Pos]bool{}
	for _, p := range obstacles {
		walls[p] = true
	}
	dx := map[Heading]int{North: 0, East: 1, South: 0, West: -1}
	dy := map[Heading]int{North: 1, East: 0, South: -1, West: 0}
	r := RobotEnd{heading: North}
	for _, c := range commands {
		switch c {
		case 'L':
			r.heading = (r.heading + 3) % 4
		case 'R':
			r.heading = (r.heading + 1) % 4
		default:
			s := 1
			if c == 'B' {
				s = -1
			}
			nx, ny := r.x+s*dx[r.heading], r.y+s*dy[r.heading]
			if nx >= 0 && nx < width && ny >= 0 && ny < height && !walls[Pos{nx, ny}] {
				r.x, r.y = nx, ny
			} else {
				r.blocked++
			}
		}
	}
	return r, nil
}
