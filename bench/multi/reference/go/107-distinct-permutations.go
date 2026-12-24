package main

func permWalk(counts *[26]int, prefix []byte, left int, out *[]string) {
	if left == 0 {
		*out = append(*out, string(prefix))
		return
	}
	for k := 0; k < 26; k++ {
		if counts[k] > 0 {
			counts[k]--
			permWalk(counts, append(prefix, byte('a'+k)), left-1, out)
			counts[k]++
		}
	}
}

func distinct_permutations(letters string) []string {
	var counts [26]int
	for i := 0; i < len(letters); i++ {
		counts[letters[i]-'a']++
	}
	out := []string{}
	permWalk(&counts, make([]byte, 0, len(letters)), len(letters), &out)
	return out
}
