//! Regular expressions as GNU m4 reads them: the GNU "emacs" syntax, where
//! `\(`, `\)` and `\|` are operators and `(`, `)`, `|`, `{`, `}` are ordinary
//! characters. A match is the leftmost one, and the longest at that position.

#[derive(Debug, Clone)]
enum Node {
    Byte(u8),
    /// `.`: any byte but a newline
    Any,
    Set(Box<[bool; 256]>),
    /// beginning of a line
    Bol,
    /// end of a line
    Eol,
    BufStart,
    BufEnd,
    WordBoundary,
    NotWordBoundary,
    WordStart,
    WordEnd,
    Group(usize, Box<Node>),
    Backref(usize),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    /// `e*` (min 0, unbounded), `e+` (min 1), `e?` (0 or 1)
    Repeat {
        node: Box<Node>,
        min: usize,
        many: bool,
    },
}

#[derive(Debug, Clone)]
enum Inst {
    Byte(u8),
    Any,
    Set(Box<[bool; 256]>),
    Bol,
    Eol,
    BufStart,
    BufEnd,
    WordBoundary,
    NotWordBoundary,
    WordStart,
    WordEnd,
    Save(usize),
    Backref(usize),
    /// try the first target, then the second
    Split(usize, usize),
    Jmp(usize),
    /// remember the position on entering a loop body
    Mark(usize),
    /// fail when the loop body matched nothing
    Progress(usize),
    Match,
}

/// A compiled expression.
pub(crate) struct Regex {
    prog: Vec<Inst>,
    /// number of `\(…\)` groups
    pub(crate) groups: usize,
    marks: usize,
    has_backref: bool,
}

/// The spans of a match: index 0 is the whole match, then one per group.
pub(crate) type Captures = Vec<Option<(usize, usize)>>;

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
    groups: usize,
    depth: usize,
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

impl<'a> Parser<'a> {
    fn at(&self, lit: &[u8]) -> bool {
        self.s[self.pos..].starts_with(lit)
    }

    fn alternation(&mut self) -> Result<Node, String> {
        let mut branches = vec![self.concat()?];
        while self.at(b"\\|") {
            self.pos += 2;
            branches.push(self.concat()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().unwrap()
        } else {
            Node::Alt(branches)
        })
    }

    fn concat(&mut self) -> Result<Node, String> {
        let mut items: Vec<Node> = Vec::new();
        loop {
            if self.pos >= self.s.len() || self.at(b"\\|") || self.at(b"\\)") {
                break;
            }
            let at_start = items.is_empty();
            let c = self.s[self.pos];
            let atom = match c {
                b'*' | b'+' | b'?' if !at_start => {
                    self.pos += 1;
                    let prev = items.pop().unwrap();
                    Node::Repeat {
                        node: Box::new(prev),
                        min: (c == b'+') as usize,
                        many: c != b'?',
                    }
                }
                b'^' if at_start => {
                    self.pos += 1;
                    Node::Bol
                }
                b'$' if self.pos + 1 == self.s.len()
                    || self.s[self.pos + 1..].starts_with(b"\\|")
                    || self.s[self.pos + 1..].starts_with(b"\\)") =>
                {
                    self.pos += 1;
                    Node::Eol
                }
                b'.' => {
                    self.pos += 1;
                    Node::Any
                }
                b'[' => self.bracket()?,
                b'\\' => self.escape()?,
                _ => {
                    self.pos += 1;
                    Node::Byte(c)
                }
            };
            // an anchor is not something to repeat: `^*` is a literal star
            // after the anchor, and `*` first in an expression is literal
            items.push(atom);
        }
        Ok(if items.len() == 1 {
            items.pop().unwrap()
        } else {
            Node::Concat(items)
        })
    }

    fn escape(&mut self) -> Result<Node, String> {
        self.pos += 1;
        let Some(&c) = self.s.get(self.pos) else {
            return Err("Trailing backslash".into());
        };
        self.pos += 1;
        Ok(match c {
            b'(' => {
                self.groups += 1;
                let index = self.groups;
                self.depth += 1;
                let inner = self.alternation()?;
                if !self.at(b"\\)") {
                    return Err("Unmatched ( or \\(".into());
                }
                self.pos += 2;
                self.depth -= 1;
                Node::Group(index, Box::new(inner))
            }
            b')' => return Err("Unmatched ) or \\)".into()),
            b'|' => unreachable!("handled by the callers"),
            b'1'..=b'9' => {
                let n = (c - b'0') as usize;
                if n > self.groups {
                    return Err("Invalid back reference".into());
                }
                Node::Backref(n)
            }
            b'w' => Node::Set(Box::new(std::array::from_fn(|i| is_word(i as u8)))),
            b'W' => Node::Set(Box::new(std::array::from_fn(|i| !is_word(i as u8)))),
            b's' => Node::Set(Box::new(std::array::from_fn(|i| {
                crate::engine::is_space(i as u8)
            }))),
            b'S' => Node::Set(Box::new(std::array::from_fn(|i| {
                !crate::engine::is_space(i as u8)
            }))),
            b'<' => Node::WordStart,
            b'>' => Node::WordEnd,
            b'b' => Node::WordBoundary,
            b'B' => Node::NotWordBoundary,
            b'`' => Node::BufStart,
            b'\'' => Node::BufEnd,
            other => Node::Byte(other),
        })
    }

    fn bracket(&mut self) -> Result<Node, String> {
        const UNMATCHED: &str = "Unmatched [, [^, [:, [., or [=";
        self.pos += 1;
        let mut set = [false; 256];
        let negate = self.s.get(self.pos) == Some(&b'^');
        if negate {
            self.pos += 1;
        }
        let mut first = true;
        loop {
            let Some(&c) = self.s.get(self.pos) else {
                return Err(UNMATCHED.into());
            };
            if c == b']' && !first {
                self.pos += 1;
                break;
            }
            first = false;
            // `[:alpha:]` is not a class in this syntax: its characters are
            // members like any other
            self.pos += 1;
            // a range, unless the dash is last
            if self.s.get(self.pos) == Some(&b'-')
                && self.s.get(self.pos + 1).is_some_and(|&e| e != b']')
            {
                let end = self.s[self.pos + 1];
                self.pos += 2;
                if end < c {
                    return Err("Invalid range end".into());
                }
                for b in c..=end {
                    set[b as usize] = true;
                }
            } else {
                set[c as usize] = true;
            }
        }
        if negate {
            for slot in set.iter_mut() {
                *slot = !*slot;
            }
        }
        Ok(Node::Set(Box::new(set)))
    }
}

struct Compiler {
    prog: Vec<Inst>,
    marks: usize,
    has_backref: bool,
}

impl Compiler {
    fn emit(&mut self, node: &Node) {
        match node {
            Node::Byte(b) => self.prog.push(Inst::Byte(*b)),
            Node::Any => self.prog.push(Inst::Any),
            Node::Set(s) => self.prog.push(Inst::Set(s.clone())),
            Node::Bol => self.prog.push(Inst::Bol),
            Node::Eol => self.prog.push(Inst::Eol),
            Node::BufStart => self.prog.push(Inst::BufStart),
            Node::BufEnd => self.prog.push(Inst::BufEnd),
            Node::WordBoundary => self.prog.push(Inst::WordBoundary),
            Node::NotWordBoundary => self.prog.push(Inst::NotWordBoundary),
            Node::WordStart => self.prog.push(Inst::WordStart),
            Node::WordEnd => self.prog.push(Inst::WordEnd),
            Node::Backref(n) => {
                self.has_backref = true;
                self.prog.push(Inst::Backref(*n));
            }
            Node::Group(n, inner) => {
                self.prog.push(Inst::Save(2 * n));
                self.emit(inner);
                self.prog.push(Inst::Save(2 * n + 1));
            }
            Node::Concat(items) => {
                for item in items {
                    self.emit(item);
                }
            }
            Node::Alt(branches) => {
                let mut jumps = Vec::new();
                for (i, branch) in branches.iter().enumerate() {
                    if i + 1 < branches.len() {
                        let split = self.prog.len();
                        self.prog.push(Inst::Split(split + 1, 0));
                        self.emit(branch);
                        jumps.push(self.prog.len());
                        self.prog.push(Inst::Jmp(0));
                        let next = self.prog.len();
                        self.prog[split] = Inst::Split(split + 1, next);
                    } else {
                        self.emit(branch);
                    }
                }
                let end = self.prog.len();
                for j in jumps {
                    self.prog[j] = Inst::Jmp(end);
                }
            }
            Node::Repeat { node, min, many } => {
                if *min == 1 {
                    self.emit(node);
                }
                if *many {
                    let mark = self.marks;
                    self.marks += 1;
                    let split = self.prog.len();
                    self.prog.push(Inst::Split(split + 1, 0));
                    self.prog.push(Inst::Mark(mark));
                    self.emit(node);
                    self.prog.push(Inst::Progress(mark));
                    self.prog.push(Inst::Jmp(split));
                    let end = self.prog.len();
                    self.prog[split] = Inst::Split(split + 1, end);
                } else {
                    let split = self.prog.len();
                    self.prog.push(Inst::Split(split + 1, 0));
                    self.emit(node);
                    let end = self.prog.len();
                    self.prog[split] = Inst::Split(split + 1, end);
                }
            }
        }
    }
}

impl Regex {
    /// Compile `pattern`; the error is GNU regex's message.
    pub(crate) fn new(pattern: &[u8]) -> Result<Regex, String> {
        let mut p = Parser {
            s: pattern,
            pos: 0,
            groups: 0,
            depth: 0,
        };
        let node = p.alternation()?;
        if p.pos < pattern.len() {
            // only `\)` stops the parse early
            return Err("Unmatched ) or \\)".into());
        }
        let mut c = Compiler {
            prog: Vec::new(),
            marks: 0,
            has_backref: false,
        };
        c.emit(&node);
        c.prog.push(Inst::Match);
        Ok(Regex {
            prog: c.prog,
            groups: p.groups,
            marks: c.marks,
            has_backref: c.has_backref,
        })
    }

    /// The leftmost match starting at or after `from`, longest at its start.
    pub(crate) fn search(&self, text: &[u8], from: usize) -> Option<Captures> {
        (from..=text.len()).find_map(|start| self.match_at(text, start))
    }

    fn match_at(&self, text: &[u8], start: usize) -> Option<Captures> {
        let mut m = Matcher {
            re: self,
            text,
            best: None,
            saves: vec![usize::MAX; 2 * (self.groups + 1)],
            marks: vec![usize::MAX; self.marks],
            visited: if self.has_backref {
                None
            } else {
                Some(vec![false; self.prog.len() * (text.len() + 1)])
            },
            steps: 0,
        };
        m.run(0, start);
        let (end, saves) = m.best?;
        let mut caps: Captures = vec![Some((start, end))];
        for g in 1..=self.groups {
            let (a, b) = (saves[2 * g], saves[2 * g + 1]);
            caps.push((a != usize::MAX && b != usize::MAX && a <= b).then_some((a, b)));
        }
        Some(caps)
    }
}

struct Matcher<'a> {
    re: &'a Regex,
    text: &'a [u8],
    /// longest match so far: its end and the group positions
    best: Option<(usize, Vec<usize>)>,
    saves: Vec<usize>,
    marks: Vec<usize>,
    /// (instruction, position) pairs already explored; sound without
    /// backreferences, where a state's outcome does not depend on the path
    visited: Option<Vec<bool>>,
    steps: u64,
}

impl Matcher<'_> {
    fn run(&mut self, mut pc: usize, mut pos: usize) {
        let text = self.text;
        let word_before = |p: usize| p > 0 && is_word(text[p - 1]);
        let word_after = |p: usize| p < text.len() && is_word(text[p]);
        loop {
            self.steps += 1;
            if self.steps > 50_000_000 {
                return;
            }
            if let Some(v) = &mut self.visited {
                let key = pc * (text.len() + 1) + pos;
                if v[key] {
                    return;
                }
                v[key] = true;
            }
            match &self.re.prog[pc] {
                Inst::Match => {
                    if self.best.as_ref().is_none_or(|(end, _)| pos > *end) {
                        self.best = Some((pos, self.saves.clone()));
                    }
                    return;
                }
                Inst::Byte(b) => {
                    if text.get(pos) != Some(b) {
                        return;
                    }
                    pos += 1;
                }
                Inst::Any => {
                    if pos >= text.len() || text[pos] == b'\n' {
                        return;
                    }
                    pos += 1;
                }
                Inst::Set(set) => {
                    if pos >= text.len() || !set[text[pos] as usize] {
                        return;
                    }
                    pos += 1;
                }
                Inst::Bol => {
                    if !(pos == 0 || text[pos - 1] == b'\n') {
                        return;
                    }
                }
                Inst::Eol => {
                    if !(pos == text.len() || text[pos] == b'\n') {
                        return;
                    }
                }
                Inst::BufStart => {
                    if pos != 0 {
                        return;
                    }
                }
                Inst::BufEnd => {
                    if pos != text.len() {
                        return;
                    }
                }
                Inst::WordBoundary => {
                    if word_before(pos) == word_after(pos) {
                        return;
                    }
                }
                Inst::NotWordBoundary => {
                    if word_before(pos) != word_after(pos) {
                        return;
                    }
                }
                Inst::WordStart => {
                    if word_before(pos) || !word_after(pos) {
                        return;
                    }
                }
                Inst::WordEnd => {
                    if !word_before(pos) || word_after(pos) {
                        return;
                    }
                }
                Inst::Save(n) => {
                    let n = *n;
                    let old = self.saves[n];
                    self.saves[n] = pos;
                    self.run(pc + 1, pos);
                    self.saves[n] = old;
                    return;
                }
                Inst::Backref(n) => {
                    let (a, b) = (self.saves[2 * n], self.saves[2 * n + 1]);
                    if a == usize::MAX || b == usize::MAX || a > b {
                        return;
                    }
                    let len = b - a;
                    if pos + len > text.len() || text[a..b] != text[pos..pos + len] {
                        return;
                    }
                    pos += len;
                }
                Inst::Split(first, second) => {
                    let (first, second) = (*first, *second);
                    self.run(first, pos);
                    pc = second;
                    continue;
                }
                Inst::Jmp(target) => {
                    pc = *target;
                    continue;
                }
                Inst::Mark(n) => {
                    let n = *n;
                    let old = self.marks[n];
                    self.marks[n] = pos;
                    self.run(pc + 1, pos);
                    self.marks[n] = old;
                    return;
                }
                Inst::Progress(n) => {
                    if self.marks[*n] == pos {
                        return;
                    }
                }
            }
            pc += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(re: &str, text: &str) -> Option<(usize, usize)> {
        Regex::new(re.as_bytes())
            .unwrap()
            .search(text.as_bytes(), 0)?[0]
    }

    #[test]
    fn leftmost_longest() {
        assert_eq!(find("a\\|ab", "ab"), Some((0, 2)));
        assert_eq!(find("o w", "hello world"), Some((4, 7)));
        assert_eq!(find("z", "hello"), None);
        assert_eq!(find("a+b", "aab"), Some((0, 3)));
        assert_eq!(find("a+b", "a+b"), None);
    }

    #[test]
    fn ordinary_characters() {
        // braces, parentheses and the bar are literal
        assert_eq!(find("a\\{2\\}", "a{2}"), Some((0, 4)));
        assert_eq!(find("(", "a(b"), Some((1, 2)));
        assert_eq!(find("*a", "*a"), Some((0, 2)));
    }

    #[test]
    fn dot_and_anchors_at_newlines() {
        assert_eq!(find("a.b", "a\nb"), None);
        assert_eq!(find("^b", "a\nb"), Some((2, 3)));
        assert_eq!(find("[^a]+", "abc"), Some((1, 3)));
    }

    #[test]
    fn groups_and_backrefs() {
        let re = Regex::new(b"\\(o\\) \\(w\\)").unwrap();
        let caps = re.search(b"hello world", 0).unwrap();
        assert_eq!(caps, vec![Some((4, 7)), Some((4, 5)), Some((6, 7))]);
        assert_eq!(find("\\(a\\)\\1", "baab"), Some((1, 3)));
    }
}
