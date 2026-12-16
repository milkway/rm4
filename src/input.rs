//! The input stack.
//!
//! m4 reads characters from a stack of sources: files, and text pushed back
//! by macro expansion, which is read again before whatever was beneath it.
//! Tokens run seamlessly from one source into the next.

use std::rc::Rc;

use crate::engine::BuiltinId;

/// One source on the stack.
pub(crate) enum Frame {
    /// Text pushed back for rescanning (a macro expansion, wrapped text).
    /// It carries the place of the call that produced it: that is where
    /// its diagnostics and `__line__` point.
    Text {
        data: Vec<u8>,
        pos: usize,
        at: Location,
    },
    /// A file (or standard input, or a named string).
    File {
        data: Vec<u8>,
        pos: usize,
        name: Rc<str>,
        line: u32,
    },
    /// The definition of a builtin, as `defn` hands it over.
    Builtin(BuiltinId),
}

/// A file name and a line in it; line 0 when no file is being read.
pub(crate) type Location = (Rc<str>, u32);

/// What the next thing on the input is.
pub(crate) enum Peek {
    Byte(u8),
    Builtin,
    Eof,
}

#[derive(Default)]
pub(crate) struct Input {
    stack: Vec<Frame>,
    /// File and line to report when no file is being read any more.
    last_file: Option<(Rc<str>, u32)>,
    /// A file was entered or left since this was last cleared.
    pub(crate) file_changed: bool,
    /// Files that ended: where each ended, and where reading went on
    /// (`None` after the last one). For the `i` debug flag.
    pub(crate) reverted: Vec<(Location, Option<Location>)>,
    /// Buffers of text that has been read, kept to be filled again: an
    /// expansion allocates nothing in the usual case.
    spare: Vec<Vec<u8>>,
}

impl Input {
    pub(crate) fn push_text(&mut self, text: Vec<u8>, at: Location) {
        if text.is_empty() {
            self.recycle(text);
        } else {
            // text that has been read to its end goes first, so that a
            // macro that expands to a call of itself does not pile it up
            while let Some(Frame::Text { data, pos, .. }) = self.stack.last() {
                if *pos < data.len() {
                    break;
                }
                if let Some(Frame::Text { data, .. }) = self.stack.pop() {
                    self.recycle(data);
                }
            }
            self.stack.push(Frame::Text {
                data: text,
                pos: 0,
                at,
            });
        }
    }

    pub(crate) fn push_file(&mut self, name: &str, data: Vec<u8>) {
        self.file_changed = true;
        self.stack.push(Frame::File {
            data,
            pos: 0,
            name: name.into(),
            line: 1,
        });
    }

    pub(crate) fn push_builtin(&mut self, id: BuiltinId) {
        self.stack.push(Frame::Builtin(id));
    }

    /// An empty buffer, with room from an earlier use when there is one.
    #[inline]
    pub(crate) fn buffer(&mut self) -> Vec<u8> {
        self.spare.pop().unwrap_or_default()
    }

    /// Hand a buffer back for `buffer` to give out again.
    #[inline]
    pub(crate) fn recycle(&mut self, mut buf: Vec<u8>) {
        if self.spare.len() < 256 && buf.capacity() != 0 && buf.capacity() <= 1 << 16 {
            buf.clear();
            self.spare.push(buf);
        }
    }

    /// What is left of the source on top; empty at a builtin token and at
    /// the end of the input.
    #[inline]
    pub(crate) fn rest(&mut self) -> &[u8] {
        self.settle();
        match self.stack.last() {
            Some(Frame::Text { data, pos, .. }) => &data[*pos..],
            Some(Frame::File { data, pos, .. }) => &data[*pos..],
            _ => &[],
        }
    }

    /// Consume `n` bytes of the source on top; `n` is at most the length
    /// `rest` has just returned.
    #[inline]
    pub(crate) fn advance(&mut self, n: usize) {
        match self.stack.last_mut() {
            Some(Frame::Text { pos, .. }) => *pos += n,
            Some(Frame::File {
                data, pos, line, ..
            }) => {
                *line += data[*pos..*pos + n].iter().filter(|&&b| b == b'\n').count() as u32;
                *pos += n;
            }
            _ => {}
        }
    }

    /// Drop exhausted sources from the top.
    #[inline]
    fn settle(&mut self) {
        while let Some(top) = self.stack.last() {
            let done = match top {
                Frame::Text { data, pos, .. } => *pos >= data.len(),
                Frame::File { data, pos, .. } => *pos >= data.len(),
                Frame::Builtin(_) => false,
            };
            if !done {
                break;
            }
            let popped = self.stack.pop();
            if let Some(Frame::Text { data, .. }) = popped {
                self.recycle(data);
            } else if let Some(Frame::File { name, line, .. }) = popped {
                self.last_file = Some((name.clone(), line));
                self.file_changed = true;
                let parent = self.stack.iter().rev().find_map(|f| match f {
                    Frame::File { name, line, .. } => Some((name.clone(), *line)),
                    _ => None,
                });
                self.reverted.push(((name, line), parent));
            }
        }
    }

    #[inline]
    pub(crate) fn peek(&mut self) -> Peek {
        self.settle();
        match self.stack.last() {
            None => Peek::Eof,
            Some(Frame::Text { data, pos, .. }) => Peek::Byte(data[*pos]),
            Some(Frame::File { data, pos, .. }) => Peek::Byte(data[*pos]),
            Some(Frame::Builtin(_)) => Peek::Builtin,
        }
    }

    /// Consume one byte. Only after `peek` returned `Byte`.
    #[inline]
    pub(crate) fn bump(&mut self) -> u8 {
        match self.stack.last_mut() {
            Some(Frame::Text { data, pos, .. }) => {
                let b = data[*pos];
                *pos += 1;
                b
            }
            Some(Frame::File {
                data, pos, line, ..
            }) => {
                let b = data[*pos];
                *pos += 1;
                if b == b'\n' {
                    *line += 1;
                }
                b
            }
            _ => unreachable!("bump without a byte to read"),
        }
    }

    /// Consume a builtin token. Only after `peek` returned `Builtin`.
    pub(crate) fn take_builtin(&mut self) -> BuiltinId {
        match self.stack.pop() {
            Some(Frame::Builtin(id)) => id,
            _ => unreachable!("take_builtin without a builtin on top"),
        }
    }

    /// Drop a builtin token that sits where text was expected.
    pub(crate) fn skip_builtin(&mut self) {
        if matches!(self.stack.last(), Some(Frame::Builtin(_))) {
            self.stack.pop();
        }
    }

    /// Whether the input continues with `s`, without consuming anything.
    /// Looks across sources; a builtin token ends the lookahead.
    pub(crate) fn looking_at(&mut self, s: &[u8]) -> bool {
        self.settle();
        // nearly always the answer is in the source on top
        if let Some(Frame::Text { data, pos, .. } | Frame::File { data, pos, .. }) =
            self.stack.last()
        {
            let rest = &data[*pos..];
            if rest.len() >= s.len() {
                return rest[..s.len()] == *s;
            }
        }
        let mut need = s;
        for frame in self.stack.iter().rev() {
            let rest: &[u8] = match frame {
                Frame::Text { data, pos, .. } => &data[*pos..],
                Frame::File { data, pos, .. } => &data[*pos..],
                Frame::Builtin(_) => return false,
            };
            let n = rest.len().min(need.len());
            if rest[..n] != need[..n] {
                return false;
            }
            need = &need[n..];
            if need.is_empty() {
                return true;
            }
        }
        need.is_empty()
    }

    /// Consume `n` bytes that `looking_at` has just matched.
    pub(crate) fn skip(&mut self, mut n: usize) {
        while n > 0 {
            let k = self.rest().len().min(n);
            if k == 0 {
                return;
            }
            self.advance(k);
            n -= k;
        }
    }

    /// The file being read and the current line in it.
    pub(crate) fn location(&self) -> Location {
        for frame in self.stack.iter().rev() {
            match frame {
                Frame::File { name, line, .. } => return (name.clone(), *line),
                Frame::Text { at, .. } => return at.clone(),
                Frame::Builtin(_) => {}
            }
        }
        match &self.last_file {
            Some((name, line)) => (name.clone(), *line),
            None => ("".into(), 0),
        }
    }

    /// Forget where the last file ended: nothing is being read any more.
    pub(crate) fn clear_location(&mut self) {
        self.last_file = None;
    }
}
