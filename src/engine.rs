//! Reconstruct changes using parser-backed token alignment. The verifier compares
//! the full parsed structure, protected token contents, and comment placement.
use imara_diff::{Algorithm, diff, intern::InternedInput};
use oxc_allocator::Allocator;
use oxc_parser::{ParseOptions, Parser, config::TokensParserConfig};
use oxc_span::{ContentEq, SourceType};
use std::{ops::Range, path::Path};

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_TOKENS: usize = 250_000;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Cleaned(String),
    Unchanged,
    Skipped(&'static str),
}

#[derive(Debug, Clone)]
struct Token<'a> {
    span: Range<usize>,
    raw: &'a str,
    comment: bool,
}

#[derive(Clone, Copy)]
struct Policy {
    punctuation: bool,
    quotes: bool,
}

fn tokens<'a>(source: &'a str, result: &oxc_parser::ParserReturn<'a>) -> Option<Vec<Token<'a>>> {
    let mut out = Vec::new();
    for token in &result.tokens {
        let span = token.start() as usize..token.end() as usize;
        if span.is_empty() {
            continue;
        }
        out.push(Token {
            raw: source.get(span.clone())?,
            span,
            comment: false,
        });
    }
    for comment in &result.program.comments {
        let span = comment.span.start as usize..comment.span.end as usize;
        out.push(Token {
            raw: source.get(span.clone())?,
            span,
            comment: true,
        });
    }
    if let Some(hashbang) = &result.program.hashbang {
        let span = hashbang.span.start as usize..hashbang.span.end as usize;
        if !out.iter().any(|t| t.span == span) {
            out.push(Token {
                raw: source.get(span.clone())?,
                span,
                comment: true,
            });
        }
    }
    out.sort_unstable_by_key(|t| (t.span.start, t.span.end));
    // Some syntax uses lexer context changes. Refuse incomplete/overlapping
    // streams rather than assuming a gap is whitespace.
    let mut end = 0;
    for t in &out {
        if t.span.start < end
            || !source
                .get(end..t.span.start)?
                .chars()
                .all(char::is_whitespace)
        {
            return None;
        }
        end = t.span.end;
    }
    if out.len() > MAX_TOKENS || !source.get(end..)?.chars().all(char::is_whitespace) {
        return None;
    }
    Some(out)
}

fn projected<'a>(tokens: &[Token<'a>], policy: Policy) -> Vec<(usize, &'a str)> {
    tokens
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            if policy.punctuation
                && !t.comment
                && (matches!(t.raw, ";" | "(" | ")")
                    || (t.raw == ","
                        && tokens
                            .get(i + 1)
                            .is_some_and(|n| !n.comment && matches!(n.raw, ")" | "]" | "}"))))
            {
                return None;
            }
            let raw = t.raw;
            // A simple string whose contents have no escapes or quote characters.
            // Prefix classification is encoded in the tuple below, avoiding
            // collisions between identifiers and string contents.
            Some((i, raw))
        })
        .collect()
}

fn key(raw: &str, policy: Policy) -> (bool, &str) {
    let b = raw.as_bytes();
    if policy.quotes && b.len() >= 2 && matches!(b[0], b'\'' | b'"') && b[0] == b[b.len() - 1] {
        let inner = &raw[1..raw.len() - 1];
        if !inner.contains(['\\', '\r', '\n']) {
            return (true, inner);
        }
    }
    (false, raw)
}

fn reconstruct(
    base: &str,
    working: &str,
    a: &[Token],
    b: &[Token],
    policy: Policy,
    mode: u8,
) -> Option<String> {
    let old = projected(a, policy);
    let new = projected(b, policy);
    let mut input: InternedInput<(bool, &str)> = InternedInput::default();
    input.update_before(old.iter().map(|(_, raw)| key(raw, policy)));
    input.update_after(new.iter().map(|(_, raw)| key(raw, policy)));
    let mut hunks = Vec::new();
    if mode == 2 {
        if old.len() != new.len() {
            return None;
        }
        for (i, (a, b)) in input.before.iter().zip(&input.after).enumerate() {
            if a != b {
                hunks.push((i..i + 1, i..i + 1));
            }
        }
        if hunks.len() > 64 {
            return None;
        }
    } else if mode == 3 {
        let start = input
            .before
            .iter()
            .zip(&input.after)
            .take_while(|(a, b)| a == b)
            .count();
        let tail = input.before[start..]
            .iter()
            .rev()
            .zip(input.after[start..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        if start + tail < old.len() || start + tail < new.len() {
            hunks.push((start..old.len() - tail, start..new.len() - tail));
        }
    } else {
        diff(
            Algorithm::Histogram,
            &input,
            |x: Range<u32>, y: Range<u32>| {
                hunks.push((
                    x.start as usize..x.end as usize,
                    y.start as usize..y.end as usize,
                ))
            },
        );
    }
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for (x, y) in hunks {
        let a_token = |i: usize| &a[old[i].0];
        let b_token = |i: usize| &b[new[i].0];
        if !x.is_empty() {
            let range = a_token(x.start).span.start..a_token(x.end - 1).span.end;
            let value = if y.is_empty() {
                String::new()
            } else {
                working[b_token(y.start).span.start..b_token(y.end - 1).span.end].to_owned()
            };
            edits.push((range, value));
        } else if !y.is_empty() {
            let start = b_token(y.start).span.start;
            let end = b_token(y.end - 1).span.end;
            // Include new punctuation from the target gap when inserting code.
            // Verification will reject any spurious/missing punctuation.
            if x.start < old.len() && mode != 1 {
                let point = a_token(x.start).span.start;
                let next = if y.end < new.len() {
                    b_token(y.end).span.start
                } else {
                    end
                };
                edits.push((point..point, working[start..next].to_owned()));
            } else if x.start > 0 {
                let point = a_token(x.start - 1).span.end;
                let prev = if y.start > 0 {
                    b_token(y.start - 1).span.end
                } else {
                    start
                };
                edits.push((point..point, working[prev..end].to_owned()));
            } else {
                edits.push((0..0, working[..end].to_owned()));
            }
        }
    }
    let mut result = String::with_capacity(base.len());
    let mut cursor = 0;
    for (range, value) in edits {
        result.push_str(base.get(cursor..range.start)?);
        result.push_str(&value);
        cursor = range.end;
    }
    result.push_str(base.get(cursor..)?);
    Some(result)
}

fn comment_context(source: &str, all: &[Token], policy: Policy) -> Vec<(usize, usize)> {
    // Protect line-sensitive comments and directives by requiring equal
    // newline adjacency to significant neighbouring tokens.
    let significant = projected(all, policy);
    significant
        .iter()
        .enumerate()
        .filter_map(|(i, (index, _))| {
            let t = &all[*index];
            if !t.comment {
                return None;
            }
            let prev = i
                .checked_sub(1)
                .map(|p| all[significant[p].0].span.end)
                .unwrap_or(0);
            let next = significant
                .get(i + 1)
                .map(|p| all[p.0].span.start)
                .unwrap_or(source.len());
            Some((
                source[prev..t.span.start]
                    .chars()
                    .filter(|&ch| ch == '\n' || ch == '\r')
                    .count(),
                source[t.span.end..next]
                    .chars()
                    .filter(|&ch| ch == '\n' || ch == '\r')
                    .count(),
            ))
        })
        .collect()
}

pub fn clean(path: &Path, base: &str, working: &str) -> Outcome {
    if base == working {
        return Outcome::Unchanged;
    }
    if base.len().max(working.len()) > MAX_BYTES {
        return Outcome::Skipped("file exceeds size limit");
    }
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    if !matches!(
        ext,
        "js" | "mjs" | "cjs" | "ts" | "mts" | "cts" | "jsx" | "tsx"
    ) {
        return Outcome::Skipped("unsupported language");
    }
    // CRLF is handled by the repository layer. Mixed line endings and BOM are
    // refused there and never normalized silently.
    let Ok(ty) = SourceType::from_path(path) else {
        return Outcome::Skipped("unknown source type");
    };
    let options = ParseOptions {
        preserve_parens: false,
        ..ParseOptions::default()
    };
    let old_arena = Allocator::default();
    let new_arena = Allocator::default();
    let old = Parser::new(&old_arena, base, ty)
        .with_options(options)
        .with_config(TokensParserConfig)
        .parse();
    let new = Parser::new(&new_arena, working, ty)
        .with_options(options)
        .with_config(TokensParserConfig)
        .parse();
    if old.diagnostics.has_errors()
        || new.diagnostics.has_errors()
        || old.fatal_error
        || new.fatal_error
    {
        return Outcome::Skipped("syntax errors in original or modified file");
    }
    let Some(a) = tokens(base, &old) else {
        return Outcome::Skipped("incomplete original token stream");
    };
    let Some(b) = tokens(working, &new) else {
        return Outcome::Skipped("incomplete modified token stream");
    };
    let mut best: Option<((usize, usize), String)> = None;
    let mut verified_any = false;
    let initial_cost = cost(base, working);
    for policy in [
        Policy {
            punctuation: true,
            quotes: true,
        },
        Policy {
            punctuation: false,
            quotes: true,
        },
        Policy {
            punctuation: false,
            quotes: false,
        },
    ] {
        for mode in 0..4 {
            let Some(candidate) = reconstruct(base, working, &a, &b, policy, mode) else {
                continue;
            };
            if candidate == working {
                verified_any = true;
                continue;
            }
            let arena = Allocator::default();
            let parsed = Parser::new(&arena, &candidate, ty)
                .with_options(options)
                .with_config(TokensParserConfig)
                .parse();
            if parsed.fatal_error
                || parsed.diagnostics.has_errors()
                || !parsed.program.content_eq(&new.program)
            {
                continue;
            }
            let Some(c) = tokens(&candidate, &parsed) else {
                continue;
            };
            // Keep literals, comments, identifier escapes and template/regex
            // spelling. Only explicitly eligible formatting tokens are ignored.
            let keys = |ts: &[Token<'_>]| {
                projected(ts, policy)
                    .into_iter()
                    .map(|(_, raw)| {
                        let (q, s) = key(raw, policy);
                        (q, s.to_owned())
                    })
                    .collect::<Vec<_>>()
            };
            if keys(&c) != keys(&b)
                || comment_context(&candidate, &c, policy) != comment_context(working, &b, policy)
            {
                continue;
            }
            verified_any = true;
            let cost = cost(base, &candidate);
            if cost < initial_cost && best.as_ref().is_none_or(|(previous, _)| cost < *previous) {
                best = Some((cost, candidate));
            }
        }
    }
    if let Some((_, candidate)) = best {
        Outcome::Cleaned(candidate)
    } else if verified_any {
        Outcome::Unchanged
    } else {
        Outcome::Skipped("no reconstruction passed verification")
    }
}

fn cost(base: &str, target: &str) -> (usize, usize) {
    let lines = changed_lines(base, target);
    if base.len().max(target.len()) > 128 * 1024 {
        return (lines, 0);
    }
    let mut input: InternedInput<u8> = InternedInput::default();
    input.update_before(base.bytes());
    input.update_after(target.bytes());
    let mut bytes = 0;
    diff(
        Algorithm::Histogram,
        &input,
        |a: Range<u32>, b: Range<u32>| bytes += a.len() + b.len(),
    );
    (lines, bytes)
}

pub fn changed_lines(base: &str, target: &str) -> usize {
    use imara_diff::sources::lines_with_terminator;
    let input = InternedInput::new(lines_with_terminator(base), lines_with_terminator(target));
    let mut count = 0;
    diff(
        Algorithm::Histogram,
        &input,
        |a: Range<u32>, b: Range<u32>| count += a.len() + b.len(),
    );
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    fn js(base: &str, working: &str) -> Outcome {
        clean(Path::new("file.js"), base, working)
    }
    #[test]
    fn simple_operator() {
        let a = "function f(x) {\n  return x < 3;\n}\n";
        let w = "function f( x ) {\n    return x <= 3\n}\n\n";
        assert_eq!(js(a, w), Outcome::Cleaned(a.replace('<', "<=")));
    }
    #[test]
    fn formatting_only() {
        let a = "const a = 'hi';\n";
        assert_eq!(js(a, "const a=\"hi\"\n"), Outcome::Cleaned(a.into()));
    }
    #[test]
    fn string_space_is_an_edit() {
        let a = "const a = 'x y';\nconst b=42;\n";
        let w = "const a = \"xy\";\nconst b = 42;\n";
        let Outcome::Cleaned(result) = js(a, w) else {
            panic!("expected cleanup")
        };
        assert!(result.contains("\"xy\""));
    }
    #[test]
    fn asi_must_survive() {
        let a = "function f() {\n  return 1;\n}\n";
        let w = "function f(){\n return\n 1;\n}\n";
        assert_ne!(js(a, w), Outcome::Cleaned(a.into()));
    }
    #[test]
    fn invalid_code_is_refused() {
        assert!(matches!(
            js("const a=1;\n", "const a = {;\n"),
            Outcome::Skipped(_)
        ));
    }
    #[test]
    fn tagged_template_raw_is_significant() {
        let a = "const a=tag`a b`;\n";
        let b = "const a = tag`ab`;\n";
        assert_ne!(js(a, b), Outcome::Cleaned(a.into()));
    }
}
