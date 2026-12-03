#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Line,
    OuterDoc,
    InnerDoc,
    Block,
}

#[derive(Debug)]
pub struct Comment {
    pub line: usize,
    pub lines: usize,
    pub kind: Kind,
    pub trailing: bool,
    pub text: String,
}

impl Comment {
    pub fn end_line(&self) -> usize {
        self.line + self.lines - 1
    }

    pub fn body(&self) -> &str {
        self.text
            .trim_start_matches(['/', '!', '#', '*'])
            .trim_start()
    }
}

pub struct Rust {
    pub comments: Vec<Comment>,
    pub code: Vec<char>,
}

pub fn rust(src: &str) -> Rust {
    let s: Vec<char> = src.chars().collect();
    let mut code = s.clone();
    let mut comments = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let mut line_has_code = false;
    while i < s.len() {
        let c = s[i];
        let next = s.get(i + 1).copied();
        let end = if c == '\n' {
            line += 1;
            line_has_code = false;
            i + 1
        } else if c == '/' && next == Some('/') {
            let end = line_end(&s, i);
            let text: String = s[i..end].iter().collect();
            let kind = if text.starts_with("///") && !text.starts_with("////") {
                Kind::OuterDoc
            } else if text.starts_with("//!") {
                Kind::InnerDoc
            } else {
                Kind::Line
            };
            comments.push(Comment {
                line,
                lines: 1,
                kind,
                trailing: line_has_code,
                text: text.trim_end().to_string(),
            });
            blank(&mut code, i, end);
            end
        } else if c == '/' && next == Some('*') {
            let end = block_end(&s, i);
            let text: String = s[i..end].iter().collect();
            let kind = if text.starts_with("/**") && !text.starts_with("/***") && text != "/**/" {
                Kind::OuterDoc
            } else if text.starts_with("/*!") {
                Kind::InnerDoc
            } else {
                Kind::Block
            };
            let newlines = text.matches('\n').count();
            comments.push(Comment {
                line,
                lines: newlines + 1,
                kind,
                trailing: line_has_code,
                text: text.lines().next().unwrap_or("").trim_end().to_string(),
            });
            blank(&mut code, i, end);
            line += newlines;
            end
        } else if let Some(end) = literal_end(&s, i) {
            line_has_code = true;
            line += s[i..end].iter().filter(|&&c| c == '\n').count();
            blank(&mut code, i, end);
            code[i] = '0';
            end
        } else {
            line_has_code |= !c.is_whitespace();
            i + 1
        };
        i = end;
    }
    Rust { comments, code }
}

fn line_end(s: &[char], from: usize) -> usize {
    s[from..]
        .iter()
        .position(|&c| c == '\n')
        .map_or(s.len(), |p| from + p)
}

fn block_end(s: &[char], from: usize) -> usize {
    let mut depth = 0;
    let mut j = from;
    while j < s.len() {
        if s[j] == '/' && s.get(j + 1) == Some(&'*') {
            depth += 1;
            j += 2;
        } else if s[j] == '*' && s.get(j + 1) == Some(&'/') {
            depth -= 1;
            j += 2;
            if depth == 0 {
                return j;
            }
        } else {
            j += 1;
        }
    }
    s.len()
}

fn blank(code: &mut [char], from: usize, to: usize) {
    for c in &mut code[from..to] {
        if *c != '\n' {
            *c = ' ';
        }
    }
}

fn is_ident(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || *c == '_')
}

fn literal_end(s: &[char], i: usize) -> Option<usize> {
    let c = s[i];
    let prev_ident = i > 0 && is_ident(s.get(i - 1));
    match c {
        '"' => Some(string_end(s, i + 1, '"')),
        '\'' => char_end(s, i),
        'r' | 'b' | 'c' if !prev_ident => {
            let mut j = i + 1;
            if c != 'r' && s.get(j) == Some(&'r') {
                j += 1;
            } else if c != 'r' {
                return (s.get(j) == Some(&'"')).then(|| string_end(s, j + 1, '"'));
            }
            let hashes = s[j..].iter().take_while(|&&c| c == '#').count();
            if s.get(j + hashes) != Some(&'"') {
                return None;
            }
            let close: Vec<char> = std::iter::once('"')
                .chain(std::iter::repeat_n('#', hashes))
                .collect();
            let body = j + hashes + 1;
            let end = (body..s.len())
                .find(|&k| s[k..].starts_with(&close))
                .map_or(s.len(), |k| k + close.len());
            Some(end)
        }
        _ => None,
    }
}

fn string_end(s: &[char], from: usize, quote: char) -> usize {
    let mut j = from;
    while j < s.len() && s[j] != quote {
        if s[j] == '\\' {
            j += 1;
        }
        j += 1;
    }
    (j + 1).min(s.len())
}

fn char_end(s: &[char], i: usize) -> Option<usize> {
    if s.get(i + 1) == Some(&'\\') {
        let close = s.get(i + 3..)?.iter().position(|&c| c == '\'')?;
        return Some(i + 3 + close + 1);
    }
    (s.get(i + 2) == Some(&'\'')).then_some(i + 3)
}

pub fn c_like(src: &str) -> Vec<Comment> {
    let s: Vec<char> = src.chars().collect();
    let mut comments = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let mut line_has_code = false;
    while i < s.len() {
        let c = s[i];
        let next = s.get(i + 1).copied();
        let end = if c == '\n' {
            line += 1;
            line_has_code = false;
            i + 1
        } else if c == '/' && next == Some('/') {
            let end = line_end(&s, i);
            comments.push(Comment {
                line,
                lines: 1,
                kind: Kind::Line,
                trailing: line_has_code,
                text: s[i..end].iter().collect::<String>().trim_end().to_string(),
            });
            end
        } else if c == '/' && next == Some('*') {
            let end = s[i + 2..]
                .windows(2)
                .position(|w| w == ['*', '/'])
                .map_or(s.len(), |p| i + 2 + p + 2);
            let text: String = s[i..end].iter().collect();
            let newlines = text.matches('\n').count();
            comments.push(Comment {
                line,
                lines: newlines + 1,
                kind: Kind::Block,
                trailing: line_has_code,
                text: text.lines().next().unwrap_or("").trim_end().to_string(),
            });
            line += newlines;
            end
        } else if matches!(c, '"' | '\'' | '`') {
            line_has_code = true;
            let mut j = i + 1;
            while j < s.len() && s[j] != c && (c == '`' || s[j] != '\n') {
                if s[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(s.len());
            line += s[i..end.min(j)].iter().filter(|&&c| c == '\n').count();
            if c != '`' && s.get(j) == Some(&'\n') {
                j
            } else {
                end
            }
        } else {
            line_has_code |= !c.is_whitespace();
            i + 1
        };
        i = end;
    }
    comments
}

pub fn hash(src: &str, python: bool) -> Vec<Comment> {
    let mut comments = Vec::new();
    let mut triple: Option<&str> = None;
    for (n, raw) in src.lines().enumerate() {
        let text = raw.trim_end_matches('\r');
        let mut j = 0;
        let mut quote: Option<char> = None;
        let mut prev = ' ';
        while j < text.len() {
            let rest = &text[j..];
            let c = rest.chars().next().unwrap_or(' ');
            if let Some(t) = triple {
                if rest.starts_with(t) {
                    triple = None;
                    j += 3;
                } else {
                    j += c.len_utf8();
                }
                continue;
            }
            if let Some(q) = quote {
                if c == '\\' {
                    j += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
                    prev = c;
                    continue;
                } else if c == q {
                    quote = None;
                }
            } else if python && (rest.starts_with("\"\"\"") || rest.starts_with("'''")) {
                triple = Some(&rest[..3]);
                j += 3;
                continue;
            } else if c == '"' || c == '\'' {
                quote = Some(c);
            } else if c == '#' && (python || prev.is_whitespace()) {
                let trailing = !text[..j].trim().is_empty();
                comments.push(Comment {
                    line: n + 1,
                    lines: 1,
                    kind: Kind::Line,
                    trailing,
                    text: rest.trim_end().to_string(),
                });
                break;
            }
            prev = c;
            j += c.len_utf8();
        }
    }
    comments
}
