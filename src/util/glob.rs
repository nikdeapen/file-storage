use std::borrow::Cow;
use std::io::{self, ErrorKind};

/// A compiled glob pattern for filtering relative paths.
///
/// # Syntax
/// - `/` separates path segments on all platforms.
/// - `*` matches zero or more characters except `/`.
/// - `**` matches zero or more characters including `/`.
/// - `**/` at the start or after `/` matches zero or more directories.
/// - `?` matches any single character except `/`.
/// - `[abc]`, `[a-z]` and `[!a-z]` match a single character class except `/`.
/// - `\` escapes the next character.
#[derive(Clone, Debug)]
pub(crate) struct Glob {
    tokens: Vec<Token>,
    literal_prefix: String,
}

/// One state in the compiled glob matcher.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    /// Matches an exact character.
    Literal(char),

    /// Matches any single character except `/`.
    AnyChar,

    /// Matches zero or more characters except `/`.
    AnySegment,

    /// Matches zero or more characters including `/`.
    AnyPath,

    /// Epsilon-branches to either the next token or `target`.
    Branch(usize),

    /// Matches a single character (except `/`) against character ranges.
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

/// Filters paths yielded by a listing iterator against a compiled [Glob].
#[derive(Clone, Debug)]
pub(crate) struct GlobFilter {
    root_len: usize,
    separator: char,
    glob: Glob,
}

impl Glob {
    //! Parse

    /// Compiles the glob `pattern`.
    pub(crate) fn parse(pattern: &str) -> Result<Self, io::Error> {
        let chars: Vec<char> = pattern.chars().collect();
        let mut tokens: Vec<Token> = Vec::new();
        let mut i: usize = 0;

        while i < chars.len() {
            match chars[i] {
                '*' => {
                    let at_segment_start: bool = i == 0 || chars[i - 1] == '/';
                    let mut stars: usize = 0;
                    while i < chars.len() && chars[i] == '*' {
                        stars += 1;
                        i += 1;
                    }
                    if stars >= 2 {
                        if at_segment_start && i < chars.len() && chars[i] == '/' {
                            // `**/` matches zero or more directories via `Branch(len+3) AnyPath Literal('/')`.
                            let branch_target: usize = tokens.len() + 3;
                            tokens.push(Token::Branch(branch_target));
                            tokens.push(Token::AnyPath);
                            tokens.push(Token::Literal('/'));
                            i += 1;
                        } else if !matches!(tokens.last(), Some(Token::AnyPath)) {
                            tokens.push(Token::AnyPath);
                        }
                    } else if !matches!(tokens.last(), Some(Token::AnySegment | Token::AnyPath)) {
                        tokens.push(Token::AnySegment);
                    }
                }
                '?' => {
                    tokens.push(Token::AnyChar);
                    i += 1;
                }
                '[' => {
                    let (token, next_i) = Self::parse_class(&chars, i + 1)?;
                    tokens.push(token);
                    i = next_i;
                }
                '\\' => {
                    i += 1;
                    if i >= chars.len() {
                        return Err(io::Error::new(
                            ErrorKind::InvalidInput,
                            "glob pattern ends with an incomplete escape",
                        ));
                    }
                    tokens.push(Token::Literal(chars[i]));
                    i += 1;
                }
                c => {
                    tokens.push(Token::Literal(c));
                    i += 1;
                }
            }
        }

        let mut literal_prefix: String = String::new();
        for token in &tokens {
            if let Token::Literal(c) = *token {
                literal_prefix.push(c);
            } else {
                break;
            }
        }

        Ok(Self {
            tokens,
            literal_prefix,
        })
    }

    /// Parses a `[...]` character class starting right after `[`.
    fn parse_class(chars: &[char], mut i: usize) -> Result<(Token, usize), io::Error> {
        let mut negated: bool = false;
        if i < chars.len() && matches!(chars[i], '!' | '^') {
            negated = true;
            i += 1;
        }
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut first: bool = true;

        while i < chars.len() {
            if !first && chars[i] == ']' {
                return Ok((Token::Class { negated, ranges }, i + 1));
            }
            first = false;
            let start: char = Self::read_class_char(chars, &mut i)?;
            if i + 1 < chars.len() && chars[i] == '-' && chars[i + 1] != ']' {
                i += 1;
                let end: char = Self::read_class_char(chars, &mut i)?;
                if start > end {
                    return Err(io::Error::new(
                        ErrorKind::InvalidInput,
                        "invalid character range in glob pattern",
                    ));
                }
                ranges.push((start, end));
            } else {
                ranges.push((start, start));
            }
        }

        Err(io::Error::new(
            ErrorKind::InvalidInput,
            "unclosed character class in glob pattern",
        ))
    }

    /// Reads one character inside a `[...]` class, handling `\` escapes.
    fn read_class_char(chars: &[char], i: &mut usize) -> Result<char, io::Error> {
        if chars[*i] == '\\' {
            *i += 1;
            if *i >= chars.len() {
                return Err(io::Error::new(
                    ErrorKind::InvalidInput,
                    "unclosed character class in glob pattern",
                ));
            }
        }
        let c: char = chars[*i];
        *i += 1;
        Ok(c)
    }
}

impl Glob {
    //! Matching

    /// Gets the leading literal prefix adapted to the backend's `separator`.
    pub(crate) fn literal_prefix_for(&self, separator: char) -> Cow<'_, str> {
        if separator == '/' {
            Cow::Borrowed(&self.literal_prefix)
        } else {
            Cow::Owned(self.literal_prefix.replace('/', &separator.to_string()))
        }
    }

    /// Checks if the `/`-separated `path` matches the compiled glob.
    pub(crate) fn matches(&self, path: &str) -> bool {
        let len: usize = self.tokens.len();
        let mut current: Vec<bool> = vec![false; len + 1];
        let mut next: Vec<bool> = vec![false; len + 1];
        current[0] = true;
        self.epsilon_close(&mut current);

        for c in path.chars() {
            next.fill(false);
            for (i, token) in self.tokens.iter().enumerate() {
                if !current[i] {
                    continue;
                }
                match token {
                    Token::Literal(expected) if c == *expected => {
                        next[i + 1] = true;
                    }
                    Token::AnyChar if c != '/' => {
                        next[i + 1] = true;
                    }
                    Token::AnySegment if c != '/' => {
                        next[i] = true;
                    }
                    Token::AnyPath => {
                        next[i] = true;
                    }
                    Token::Class { negated, ranges } if c != '/' => {
                        let in_range: bool =
                            ranges.iter().any(|&(start, end)| c >= start && c <= end);
                        if in_range != *negated {
                            next[i + 1] = true;
                        }
                    }
                    _ => {}
                }
            }
            self.epsilon_close(&mut next);
            std::mem::swap(&mut current, &mut next);
            if !current.iter().any(|&active| active) {
                return false;
            }
        }

        current[len]
    }

    /// Propagates all zero-width transitions in `states`.
    fn epsilon_close(&self, states: &mut [bool]) {
        for (i, token) in self.tokens.iter().enumerate() {
            if !states[i] {
                continue;
            }
            match *token {
                Token::AnySegment | Token::AnyPath => {
                    states[i + 1] = true;
                }
                Token::Branch(target) => {
                    states[i + 1] = true;
                    states[target] = true;
                }
                _ => {}
            }
        }
    }
}

impl GlobFilter {
    //! Construction & Matching

    /// Creates a [GlobFilter] for paths under a folder of `root_len` bytes with `separator`.
    pub(crate) fn new(root_len: usize, separator: char, glob: Glob) -> Self {
        Self {
            root_len,
            separator,
            glob,
        }
    }

    /// Checks if a file `path` under the root folder matches the glob.
    pub(crate) fn matches_file(&self, path: &str) -> bool {
        let rel: Cow<'_, str> = self.relative(path);
        self.glob.matches(&rel)
    }

    /// Checks if a folder `path` under the root folder matches the glob.
    ///
    /// # Note
    /// - A folder matches with or without its trailing `/`, so both `b*` and `*/` match `b/`.
    pub(crate) fn matches_folder(&self, path: &str) -> bool {
        let rel: Cow<'_, str> = self.relative(path);
        self.glob.matches(&rel) || self.glob.matches(rel.trim_end_matches('/'))
    }

    /// Gets the path relative to the root folder, normalized to `/` separators.
    fn relative<'a>(&self, path: &'a str) -> Cow<'a, str> {
        let rel: &'a str = path.get(self.root_len..).unwrap_or("");
        if self.separator == '/' {
            Cow::Borrowed(rel)
        } else {
            Cow::Owned(rel.replace(self.separator, "/"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Glob;
    use std::io::ErrorKind;

    #[test]
    fn basic_wildcards() {
        let glob: Glob = Glob::parse("logs/*.txt").unwrap();
        assert_eq!(glob.literal_prefix_for('/'), "logs/");
        assert_eq!(glob.literal_prefix_for('\\'), "logs\\");
        assert!(glob.matches("logs/a.txt"));
        assert!(glob.matches("logs/.txt"));
        assert!(!glob.matches("logs/sub/a.txt"));
        assert!(!glob.matches("other/a.txt"));
    }

    #[test]
    fn double_star_patterns() {
        let any_rs: Glob = Glob::parse("**/*.rs").unwrap();
        assert_eq!(any_rs.literal_prefix_for('/'), "");
        assert!(any_rs.matches("main.rs"));
        assert!(any_rs.matches("src/main.rs"));
        assert!(any_rs.matches("src/a/b/main.rs"));
        assert!(!any_rs.matches("src/main.txt"));

        let mid: Glob = Glob::parse("a/**/b").unwrap();
        assert_eq!(mid.literal_prefix_for('/'), "a/");
        assert!(mid.matches("a/b"));
        assert!(mid.matches("a/x/b"));
        assert!(mid.matches("a/x/y/b"));
        assert!(!mid.matches("ax/b"));
        assert!(!mid.matches("a/xb"));

        let tail: Glob = Glob::parse("src/**").unwrap();
        assert_eq!(tail.literal_prefix_for('/'), "src/");
        assert!(tail.matches("src/a.rs"));
        assert!(tail.matches("src/a/b.rs"));
        assert!(!tail.matches("src2/a.rs"));

        let all: Glob = Glob::parse("**").unwrap();
        assert!(all.matches(""));
        assert!(all.matches("a"));
        assert!(all.matches("a/b/c"));
    }

    #[test]
    fn question_and_classes() {
        let q: Glob = Glob::parse("file-?.txt").unwrap();
        assert_eq!(q.literal_prefix_for('/'), "file-");
        assert!(q.matches("file-1.txt"));
        assert!(!q.matches("file-12.txt"));
        assert!(!q.matches("file-/.txt"));

        let range: Glob = Glob::parse("v[0-9].log").unwrap();
        assert!(range.matches("v0.log"));
        assert!(range.matches("v9.log"));
        assert!(!range.matches("va.log"));

        let negated: Glob = Glob::parse("[!0-9]*.txt").unwrap();
        assert!(negated.matches("a.txt"));
        assert!(!negated.matches("1.txt"));
        assert!(!negated.matches("/a.txt"));

        let escaped: Glob = Glob::parse(r"a\*b\[1\].txt").unwrap();
        assert_eq!(escaped.literal_prefix_for('/'), "a*b[1].txt");
        assert!(escaped.matches("a*b[1].txt"));
        assert!(!escaped.matches("axb1.txt"));
    }

    #[test]
    fn invalid_patterns_are_invalid_input() {
        for pattern in ["[abc", "[z-a]", "trailing\\", "[!"] {
            let error = Glob::parse(pattern).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{pattern}");
        }
    }
}
