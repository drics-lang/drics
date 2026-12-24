package main

import "errors"

type Weekday int

const (
	Monday Weekday = iota
	Tuesday
	Wednesday
	Thursday
	Friday
	Saturday
	Sunday
)

func leapYear(y int) bool {
	return (y%4 == 0 && y%100 != 0) || y%400 == 0
}

func day_of_week(date string) (Weekday, error) {
	if len(date) != 10 {
		return 0, errors.New("bad format")
	}
	for i := 0; i < 10; i++ {
		c := date[i]
		if i == 4 || i == 7 {
			if c != '-' {
				return 0, errors.New("bad format")
			}
		} else if c < '0' || c > '9' {
			return 0, errors.New("bad format")
		}
	}
	num := func(a, b int) int {
		n := 0
		for i := a; i < b; i++ {
			n = n*10 + int(date[i]-'0')
		}
		return n
	}
	y, m, d := num(0, 4), num(5, 7), num(8, 10)
	if y < 1583 {
		return 0, errors.New("bad year")
	}
	if m < 1 || m > 12 {
		return 0, errors.New("bad month")
	}
	lens := []int{31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31}
	if leapYear(y) {
		lens[1] = 29
	}
	if d < 1 || d > lens[m-1] {
		return 0, errors.New("bad day")
	}
	// Zeller's congruence: h = 0 is Saturday.
	mm, yy := m, y
	if mm < 3 {
		mm += 12
		yy--
	}
	k, j := yy%100, yy/100
	h := (d + 13*(mm+1)/5 + k + k/4 + j/4 + 5*j) % 7
	return []Weekday{Saturday, Sunday, Monday, Tuesday, Wednesday, Thursday, Friday}[h], nil
}
