package main

import "fmt"

func run_stages(items []string, stage_count int, stage func(int, string) (string, error), max_failures int) ([]string, error) {
	if stage_count < 0 || max_failures < 1 {
		panic("precondition failed: stage_count >= 0 and max_failures >= 1")
	}
	vals := append([]string{}, items...)
	failStage := make([]int, len(items))
	failMsg := make([]string, len(items))
	for i := range failStage {
		failStage[i] = -1
	}
	failures := 0
	for k := 0; k < stage_count; k++ {
		for i := range vals {
			if failStage[i] >= 0 {
				continue
			}
			v, err := stage(k, vals[i])
			if err != nil {
				failStage[i], failMsg[i] = k, err.Error()
				failures++
				if failures == max_failures {
					return nil, fmt.Errorf("aborted at stage %d on item %d: %s", k, i, err.Error())
				}
				continue
			}
			vals[i] = v
		}
	}
	out := make([]string, len(items))
	for i := range vals {
		if failStage[i] >= 0 {
			out[i] = fmt.Sprintf("failed at stage %d: %s", failStage[i], failMsg[i])
		} else {
			out[i] = "ok " + vals[i]
		}
	}
	return out, nil
}
