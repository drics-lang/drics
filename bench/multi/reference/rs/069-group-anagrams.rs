use std::collections::HashMap;

fn group_anagrams(words: &[String]) -> Vec<Vec<String>> {
    let mut index: HashMap<Vec<char>, usize> = HashMap::new();
    let mut groups: Vec<Vec<String>> = Vec::new();
    for w in words {
        let mut key: Vec<char> = w.chars().collect();
        key.sort();
        match index.get(&key) {
            Some(&g) => groups[g].push(w.clone()),
            None => {
                index.insert(key, groups.len());
                groups.push(vec![w.clone()]);
            }
        }
    }
    groups.sort_by(|a, b| b.len().cmp(&a.len()));
    groups
}
