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
    /// groups that are open where the parser is
    open: Vec<usize>,
}

/// How deep `\(` may nest, and how long a compiled expression may be.
const MAX_DEPTH: usize = 200;
const MAX_PROGRAM: usize = 1 << 18;
/// How many steps one search may take before it is given up.
const MAX_STEPS: u64 = 20_000_000;
/// The most (instruction, position) pairs remembered, in bits.
const MAX_VISITED: u64 = 1 << 28;

/// The length of the UTF-8 character at `pos`; 1 for a byte that does not
/// start a well-formed one. GNU m4 matches characters, not bytes, in a
/// UTF-8 locale, and that is the behaviour followed here.
fn char_len(text: &[u8], pos: usize) -> usize {
    let n = match text[pos] {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return 1,
    };
    match text.get(pos..pos + n) {
        Some(seq) if std::str::from_utf8(seq).is_ok() => n,
        _ => 1,
    }
}

/// Letters, digits and `_`. Bytes of a character outside ASCII count as
/// letters: most of them are, and a table of the rest is not worth it.
fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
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
                // first in an expression, or after something that matches
                // no text (`^`, `\b`, `\<`…), these are literal
                b'*' | b'+' | b'?'
                    if !at_start
                        && !matches!(
                            items.last(),
                            Some(
                                Node::Bol
                                    | Node::BufStart
                                    | Node::BufEnd
                                    | Node::WordBoundary
                                    | Node::NotWordBoundary
                                    | Node::WordStart
                                    | Node::WordEnd
                            )
                        ) =>
                {
                    self.pos += 1;
                    let (min, many) = ((c == b'+') as usize, c != b'?');
                    match items.pop().unwrap() {
                        // `a+*` is `a*`: one loop, not a loop of loops
                        Node::Repeat {
                            node,
                            min: m,
                            many: n,
                        } => Node::Repeat {
                            node,
                            min: m * min,
                            many: n || many,
                        },
                        prev => Node::Repeat {
                            node: Box::new(prev),
                            min,
                            many,
                        },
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
                if self.depth > MAX_DEPTH {
                    return Err("Regular expression too big".into());
                }
                self.open.push(index);
                let inner = self.alternation()?;
                self.open.pop();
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
                if n > self.groups || self.open.contains(&n) {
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
        if self.pos + 1 == self.s.len() {
            return Err("Invalid regular expression".into());
        }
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
            // `[.a.]` and `[=a=]` name one character; `[:alpha:]` is not a
            // class in this syntax: its characters are members like any other
            let rest = &self.s[self.pos..];
            if rest.len() >= 5
                && rest[0] == b'['
                && (rest[1] == b'.' || rest[1] == b'=')
                && rest[3] == rest[1]
                && rest[4] == b']'
            {
                set[rest[2] as usize] = true;
                self.pos += 5;
                continue;
            }
            self.pos += 1;
            // a range, unless the dash is last
            if self.s.get(self.pos) == Some(&b'-')
                && self.s.get(self.pos + 1).is_some_and(|&e| e != b']')
            {
                let end = self.s[self.pos + 1];
                self.pos += 2;
                // a range that runs backwards is empty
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
    too_big: bool,
}

impl Compiler {
    fn emit(&mut self, node: &Node) {
        if self.prog.len() > MAX_PROGRAM {
            self.too_big = true;
            return;
        }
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
            open: Vec::new(),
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
            too_big: false,
        };
        c.emit(&node);
        if c.too_big {
            return Err("Regular expression too big".into());
        }
        c.prog.push(Inst::Match);
        Ok(Regex {
            prog: c.prog,
            groups: p.groups,
            marks: c.marks,
            has_backref: c.has_backref,
        })
    }

    /// The leftmost match starting at or after `from`, longest at its
    /// start. `Err` when the search was given up as too long.
    pub(crate) fn search(&self, text: &[u8], from: usize) -> Result<Option<Captures>, String> {
        let bits = self.prog.len() as u64 * (text.len() as u64 + 1);
        let mut m = Matcher {
            re: self,
            text,
            best: None,
            saves: vec![usize::MAX; 2 * (self.groups + 1)],
            marks: vec![usize::MAX; self.marks],
            // what failed from one start fails from the next: one table
            // serves the whole search
            visited: (!self.has_backref && bits <= MAX_VISITED)
                .then(|| vec![0u64; (bits as usize).div_ceil(64)]),
            steps: 0,
            stack: Vec::new(),
        };
        for start in from..=text.len() {
            m.run(start)?;
            if let Some((end, saves)) = m.best.take() {
                let mut caps: Captures = vec![Some((start, end))];
                for g in 1..=self.groups {
                    let (a, b) = (saves[2 * g], saves[2 * g + 1]);
                    caps.push((a != usize::MAX && b != usize::MAX && a <= b).then_some((a, b)));
                }
                return Ok(Some(caps));
            }
        }
        Ok(None)
    }
}

/// Something to come back to.
enum Job {
    Try(usize, usize),
    RestoreSave(usize, usize),
    RestoreMark(usize, usize),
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
    visited: Option<Vec<u64>>,
    steps: u64,
    stack: Vec<Job>,
}

impl Matcher<'_> {
    /// Explore every way to match from `start`, keeping the longest.
    fn run(&mut self, start: usize) -> Result<(), String> {
        self.saves.fill(usize::MAX);
        self.marks.fill(usize::MAX);
        self.stack.clear();
        self.stack.push(Job::Try(0, start));
        while let Some(job) = self.stack.pop() {
            match job {
                Job::RestoreSave(n, old) => self.saves[n] = old,
                Job::RestoreMark(n, old) => self.marks[n] = old,
                Job::Try(pc, pos) => self.thread(pc, pos)?,
            }
        }
        Ok(())
    }

    /// Follow one path until it fails or matches; alternatives go on the
    /// stack.
    fn thread(&mut self, mut pc: usize, mut pos: usize) -> Result<(), String> {
        let text = self.text;
        let width = text.len() + 1;
        let word_before = |p: usize| p > 0 && is_word(text[p - 1]);
        let word_after = |p: usize| p < text.len() && is_word(text[p]);
        loop {
            self.steps += 1;
            if self.steps > MAX_STEPS {
                return Err("the expression takes too long to match".into());
            }
            if let Some(v) = &mut self.visited {
                let key = pc * width + pos;
                let (word, bit) = (key / 64, 1u64 << (key % 64));
                if v[word] & bit != 0 {
                    return Ok(());
                }
                v[word] |= bit;
            }
            match &self.re.prog[pc] {
                Inst::Match => {
                    if self.best.as_ref().is_none_or(|(end, _)| pos > *end) {
                        self.best = Some((pos, self.saves.clone()));
                    }
                    return Ok(());
                }
                Inst::Byte(b) => {
                    if text.get(pos) != Some(b) {
                        return Ok(());
                    }
                    pos += 1;
                }
                Inst::Any => {
                    if pos >= text.len() || text[pos] == b'\n' {
                        return Ok(());
                    }
                    pos += char_len(text, pos);
                }
                Inst::Set(set) => {
                    if pos >= text.len() || !set[text[pos] as usize] {
                        return Ok(());
                    }
                    // a character of several bytes goes as one when the
                    // set has all of them (`[^x]`, `\W`)
                    let n = char_len(text, pos);
                    pos += if text[pos..pos + n].iter().all(|&b| set[b as usize]) {
                        n
                    } else {
                        1
                    };
                }
                Inst::Bol => {
                    if !(pos == 0 || text[pos - 1] == b'\n') {
                        return Ok(());
                    }
                }
                Inst::Eol => {
                    if !(pos == text.len() || text[pos] == b'\n') {
                        return Ok(());
                    }
                }
                Inst::BufStart => {
                    if pos != 0 {
                        return Ok(());
                    }
                }
                Inst::BufEnd => {
                    if pos != text.len() {
                        return Ok(());
                    }
                }
                Inst::WordBoundary => {
                    if word_before(pos) == word_after(pos) {
                        return Ok(());
                    }
                }
                Inst::NotWordBoundary => {
                    if word_before(pos) != word_after(pos) {
                        return Ok(());
                    }
                }
                Inst::WordStart => {
                    if word_before(pos) || !word_after(pos) {
                        return Ok(());
                    }
                }
                Inst::WordEnd => {
                    if !word_before(pos) || word_after(pos) {
                        return Ok(());
                    }
                }
                Inst::Save(n) => {
                    // undone when the search comes back past this point
                    self.stack.push(Job::RestoreSave(*n, self.saves[*n]));
                    self.saves[*n] = pos;
                }
                Inst::Backref(n) => {
                    let (a, b) = (self.saves[2 * n], self.saves[2 * n + 1]);
                    if a == usize::MAX || b == usize::MAX || a > b {
                        return Ok(());
                    }
                    let len = b - a;
                    if pos + len > text.len() || text[a..b] != text[pos..pos + len] {
                        return Ok(());
                    }
                    pos += len;
                }
                Inst::Split(first, second) => {
                    self.stack.push(Job::Try(*second, pos));
                    pc = *first;
                    continue;
                }
                Inst::Jmp(target) => {
                    pc = *target;
                    continue;
                }
                Inst::Mark(n) => {
                    self.stack.push(Job::RestoreMark(*n, self.marks[*n]));
                    self.marks[*n] = pos;
                }
                Inst::Progress(n) => {
                    if self.marks[*n] == pos {
                        return Ok(());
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
            .search(text.as_bytes(), 0)
            .unwrap()?[0]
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
        let caps = re.search(b"hello world", 0).unwrap().unwrap();
        assert_eq!(caps, vec![Some((4, 7)), Some((4, 5)), Some((6, 7))]);
        assert_eq!(find("\\(a\\)\\1", "baab"), Some((1, 3)));
    }

    #[test]
    fn stays_bounded() {
        // a loop of loops is one loop
        assert!(Regex::new(&[b"a".as_slice(), &[b'+'; 200]].concat()).is_ok());
        // nested groups that would double the program at each level
        let nested = format!("{}a{}", "\\(".repeat(40), "\\)+".repeat(40));
        assert!(Regex::new(nested.as_bytes()).is_err());
        // a long text does not need a deep stack
        let text = vec![b'1'; 200_000];
        let caps = Regex::new(b"1*")
            .unwrap()
            .search(&text, 0)
            .unwrap()
            .unwrap();
        assert_eq!(caps[0], Some((0, 200_000)));
        // a search that cannot finish says so
        let re = Regex::new(b"\\(1\\|11\\)*2\\1").unwrap();
        assert!(re.search(&[b'1'; 60], 0).is_err());
    }
}
