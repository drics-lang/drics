package main

var onesWords = []string{"zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
	"eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"}
var tensWords = []string{"", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"}

func belowThousand(n int) string {
	if n < 20 {
		return onesWords[n]
	}
	if n < 100 {
		if n%10 == 0 {
			return tensWords[n/10]
		}
		return tensWords[n/10] + "-" + onesWords[n%10]
	}
	s := onesWords[n/100] + " hundred"
	if n%100 != 0 {
		s += " " + belowThousand(n%100)
	}
	return s
}

func number_to_words(n int) string {
	if n < 0 || n > 999999 {
		panic("requires 0 <= n <= 999999")
	}
	if n < 1000 {
		return belowThousand(n)
	}
	s := belowThousand(n/1000) + " thousand"
	if n%1000 != 0 {
		s += " " + belowThousand(n%1000)
	}
	return s
}
