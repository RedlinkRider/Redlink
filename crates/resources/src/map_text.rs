//! The words of `MAPINFO` and `UMAPINFO` lumps.

use std::str::Chars;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Token {
    /// A name or a number.
    Word(String),
    /// What stands in quotes.
    Text(String),
    /// One of `{`, `}`, `=` and `,`.
    Mark(char),
}

impl Token {
    pub(crate) fn is_word(&self, name: &str) -> bool {
        matches!(self, Self::Word(word) if word.eq_ignore_ascii_case(name))
    }

    /// Whether it says this, with or without quotes.
    pub(crate) fn reads(&self, text: &str) -> bool {
        matches!(self, Self::Word(it) | Self::Text(it)
            if it.eq_ignore_ascii_case(text))
    }

    /// What it says, with or without quotes.
    pub(crate) fn into_text(self) -> String {
        match self {
            Self::Word(text) | Self::Text(text) => text,
            Self::Mark(mark) => mark.into(),
        }
    }
}

/// The tokens of a lump, each with its line; the first is 1.
pub(crate) fn tokens(text: &str) -> Vec<(usize, Token)> {
    let mut letters = Letters { rest: text.chars(), line: 1 };
    let mut tokens = Vec::new();
    loop {
        letters.skip_space();
        let line = letters.line;
        let Some(letter) = letters.next() else { return tokens };
        let token = match letter {
            '{' | '}' | '=' | ',' => Token::Mark(letter),
            '"' => Token::Text(letters.quoted()),
            _ => Token::Word(letters.word(letter)),
        };
        tokens.push((line, token));
    }
}

struct Letters<'a> {
    rest: Chars<'a>,
    line: usize,
}

impl Letters<'_> {
    fn next(&mut self) -> Option<char> {
        let letter = self.rest.next()?;
        self.line += usize::from(letter == '\n');
        Some(letter)
    }

    /// Skips spaces and comments.
    fn skip_space(&mut self) {
        loop {
            let rest = self.rest.as_str();
            let end = if rest.starts_with("//") {
                rest.find('\n')
            } else if let Some(comment) = rest.strip_prefix("/*") {
                comment.find("*/").map(|end| end + 4)
            } else {
                rest.find(|it: char| !it.is_whitespace() && it != '\0')
            };
            let (skipped, left) = rest.split_at(end.unwrap_or(rest.len()));
            self.line += skipped.matches('\n').count();
            self.rest = left.chars();
            if skipped.is_empty() {
                return;
            }
        }
    }

    /// Up to the closing quote; `\n` is a line's end, and any other letter
    /// after a backslash stands for itself.
    fn quoted(&mut self) -> String {
        let mut text = String::new();
        while let Some(letter) = self.next() {
            match letter {
                '"' => break,
                '\\' => text.extend(
                    self.next().map(|it| if it == 'n' { '\n' } else { it }),
                ),
                '\r' => {}
                _ => text.push(letter),
            }
        }
        text
    }

    fn word(&mut self, first: char) -> String {
        let mut word = String::from(first);
        loop {
            let rest = self.rest.as_str();
            let comment = rest.starts_with("//") || rest.starts_with("/*");
            match rest.chars().next() {
                Some(letter)
                    if !comment
                        && !letter.is_whitespace()
                        && !"{}=,\"\0".contains(letter) =>
                {
                    word.push(letter);
                    self.rest.next();
                }
                _ => return word,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Token, tokens};

    #[test]
    fn tokens_have_their_lines() {
        let word = |text: &str| Token::Word(text.to_owned());
        let text = |text: &str| Token::Text(text.to_owned());
        let found = tokens(
            "map MAP01// a { comment\n\
             { /* two\n lines */ a/b=-1,\"x\\\"\\n{ }\n\" \"\"}\n\0",
        );
        let expected = [
            (1, word("map")),
            (1, word("MAP01")),
            (2, Token::Mark('{')),
            (3, word("a/b")),
            (3, Token::Mark('=')),
            (3, word("-1")),
            (3, Token::Mark(',')),
            (3, text("x\"\n{ }\n")),
            (4, text("")),
            (4, Token::Mark('}')),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn what_is_not_closed_ends_with_the_lump() {
        assert_eq!(tokens("/* never"), []);
        let text = Token::Text("never".to_owned());
        assert_eq!(tokens("\"never"), [(1, text)]);
    }
}
