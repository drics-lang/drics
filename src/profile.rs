//! `drics run --profile` (0.9.23, PRODUCTION.md Section 8, "Profiling"): an instrumenting
//! profile of the functions of the program, kept by the interpreter as each call of a
//! function of the program starts and ends, on the VM or on the tree-walker.
//!
//! For each function: how many times it was called, its self time (in its own body, not
//! in the functions it called) and its total time (from the outermost call's start to
//! its end, so a recursive function's time is counted once). For each call path, the
//! self time spent with that path on the stack, written as folded stacks (`main;f;g N`,
//! N in microseconds), the format that flame-graph tools (`flamegraph.pl`, inferno,
//! speedscope) read.
//!
//! Counts are exact and deterministic; times are wall-clock times, measured with
//! `Instant`, and include the profiler's own small cost per call. Function literals and
//! built-in functions count toward the function of the program that runs them. Off, it
//! costs one test per call.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Instant;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub calls: u64,
    pub self_ns: u64,
    pub total_ns: u64,
}

/// A call path: a node of the tree of paths, under its parent.
#[derive(Debug)]
struct Node {
    func: usize,
    parent: usize,
    children: HashMap<usize, usize>,
    self_ns: u64,
}

/// A call that has not ended.
#[derive(Debug)]
struct Frame {
    func: usize,
    node: usize,
    start: Instant,
    child_ns: u64,
}

/// The profile of a run.
#[derive(Debug)]
pub struct Profile {
    names: Vec<String>,
    index: HashMap<String, usize>,
    stats: Vec<Stat>,
    /// The calls of each function that have not ended, for total time under recursion.
    active: Vec<u32>,
    /// Node 0 is the root, the path with nothing on the stack.
    nodes: Vec<Node>,
    frames: Vec<Frame>,
    started: Instant,
    /// The run's time, once it has ended.
    wall_ns: Option<u64>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile::new()
    }
}

fn ns(from: Instant, to: Instant) -> u64 {
    u64::try_from(to.saturating_duration_since(from).as_nanos()).unwrap_or(u64::MAX)
}

impl Profile {
    pub fn new() -> Self {
        Profile {
            names: vec![],
            index: HashMap::new(),
            stats: vec![],
            active: vec![],
            nodes: vec![Node {
                func: usize::MAX,
                parent: 0,
                children: HashMap::new(),
                self_ns: 0,
            }],
            frames: vec![],
            started: Instant::now(),
            wall_ns: None,
        }
    }

    /// A call of the function `name` starts.
    pub fn enter(&mut self, name: &str) {
        let func = match self.index.get(name) {
            Some(&f) => f,
            None => {
                let f = self.names.len();
                self.names.push(name.to_string());
                self.index.insert(name.to_string(), f);
                self.stats.push(Stat::default());
                self.active.push(0);
                f
            }
        };
        let parent = self.frames.last().map_or(0, |f| f.node);
        let node = match self.nodes[parent].children.get(&func) {
            Some(&n) => n,
            None => {
                let n = self.nodes.len();
                self.nodes.push(Node {
                    func,
                    parent,
                    children: HashMap::new(),
                    self_ns: 0,
                });
                self.nodes[parent].children.insert(func, n);
                n
            }
        };
        self.active[func] += 1;
        self.frames.push(Frame {
            func,
            node,
            start: Instant::now(),
            child_ns: 0,
        });
    }

    /// The last call that started ends, whether it returned or failed.
    pub fn leave(&mut self) {
        let Some(f) = self.frames.pop() else {
            return;
        };
        let elapsed = ns(f.start, Instant::now());
        let own = elapsed.saturating_sub(f.child_ns);
        let s = &mut self.stats[f.func];
        s.calls += 1;
        s.self_ns += own;
        self.active[f.func] -= 1;
        if self.active[f.func] == 0 {
            s.total_ns += elapsed;
        }
        self.nodes[f.node].self_ns += own;
        if let Some(p) = self.frames.last_mut() {
            p.child_ns += elapsed;
        }
    }

    /// The run has ended: calls still open (after `exit`) end now.
    pub fn finish(&mut self) {
        while !self.frames.is_empty() {
            self.leave();
        }
        self.wall_ns
            .get_or_insert_with(|| ns(self.started, Instant::now()));
    }

    /// Each function called, with its numbers, by self time (the most first), then name.
    pub fn functions(&self) -> Vec<(&str, Stat)> {
        let mut out: Vec<(&str, Stat)> = self
            .names
            .iter()
            .map(String::as_str)
            .zip(self.stats.iter().copied())
            .collect();
        out.sort_by(|a, b| b.1.self_ns.cmp(&a.1.self_ns).then(a.0.cmp(b.0)));
        out
    }

    /// The text summary, for stderr.
    pub fn summary(&self) -> String {
        let wall = self
            .wall_ns
            .unwrap_or_else(|| ns(self.started, Instant::now()));
        let fs = self.functions();
        let mut s = format!(
            "profile: {} function(s) called, {:.3} ms in all (instrumented; self time is in the \
             function's own body, total time includes its callees)\n",
            fs.len(),
            wall as f64 / 1e6
        );
        let _ = writeln!(
            s,
            "{:>12} {:>12} {:>7} {:>12}  function",
            "calls", "self ms", "self %", "total ms"
        );
        for (name, st) in fs {
            let pct = if wall == 0 {
                0.0
            } else {
                st.self_ns as f64 * 100.0 / wall as f64
            };
            let _ = writeln!(
                s,
                "{:>12} {:>12.3} {:>7.1} {:>12.3}  {name}",
                st.calls,
                st.self_ns as f64 / 1e6,
                pct,
                st.total_ns as f64 / 1e6
            );
        }
        s
    }

    /// The folded stacks: a line `main;f;g N` for each call path, N its self time in
    /// microseconds, sorted by path.
    pub fn folded(&self) -> String {
        let mut lines = vec![];
        for n in self.nodes.iter().skip(1) {
            let mut path = vec![self.names[n.func].as_str()];
            let mut p = n.parent;
            while p != 0 {
                path.push(self.names[self.nodes[p].func].as_str());
                p = self.nodes[p].parent;
            }
            path.reverse();
            lines.push(format!("{} {}", path.join(";"), n.self_ns / 1000));
        }
        lines.sort();
        let mut out = lines.join("\n");
        if !out.is_empty() {
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_calls_and_keeps_paths_and_recursion_apart() {
        let mut p = Profile::new();
        p.enter("main");
        for _ in 0..3 {
            p.enter("f");
            p.enter("f");
            p.leave();
            p.leave();
        }
        p.enter("g");
        p.leave();
        p.finish();
        let fs: HashMap<&str, Stat> = p.functions().into_iter().collect();
        assert_eq!(fs["main"].calls, 1);
        assert_eq!(fs["f"].calls, 6);
        assert_eq!(fs["g"].calls, 1);
        assert!(fs["main"].total_ns >= fs["f"].total_ns);
        assert!(fs["f"].total_ns >= fs["f"].self_ns);
        let folded = p.folded();
        let paths: Vec<&str> = folded
            .lines()
            .map(|l| l.rsplit_once(' ').unwrap().0)
            .collect();
        assert_eq!(paths, vec!["main", "main;f", "main;f;f", "main;g"]);
    }
}
