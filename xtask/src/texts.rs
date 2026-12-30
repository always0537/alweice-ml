//! Every Chinese text of the app needs an English one next to it.

#[cfg(test)]
mod tests;

use std::fs;

use proc_macro2::{Delimiter, Group, Literal, TokenStream, TokenTree};
use syn::Lit;

use crate::modes::collect_rust_files;
use crate::workspace_root;

pub fn check() -> Result<(), String> {
    let root = workspace_root()?;
    let mut files = Vec::new();
    collect_rust_files(&root.join("crates"), &mut files)?;
    files.sort();

    let mut problems = Vec::new();
    for file in files {
        let path = file.strip_prefix(&root).unwrap_or(&file).to_string_lossy();
        let path = path.replace('\\', "/");
        if !has_texts(&path) {
            continue;
        }
        let content =
            fs::read_to_string(&file).map_err(|error| format!("cannot read {path}: {error}"))?;
        let found = problems_in(&content).map_err(|error| format!("{path}: {error}"))?;
        problems.extend(
            found
                .into_iter()
                .map(|Problem { line, what }| format!("{path}:{line}: {what}")),
        );
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "texts that are not in both languages, see `text` and `text_format!` in ml-ui:\n{}",
            problems.join("\n")
        ))
    }
}

fn has_texts(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(parts.as_slice(), ["crates", _, "src", .., file] if *file != "tests.rs")
}

#[derive(Debug, PartialEq)]
struct Problem {
    line: usize,
    what: String,
}

fn problems_in(content: &str) -> Result<Vec<Problem>, String> {
    let tokens: TokenStream = content
        .parse()
        .map_err(|error| format!("cannot be read as Rust: {error}"))?;
    let mut problems = Vec::new();
    look(tokens, &mut problems);
    Ok(problems)
}

fn look(tokens: TokenStream, problems: &mut Vec<Problem>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut at = 0;
    while at < tokens.len() {
        if let Some((attribute, end)) = attribute(&tokens, at) {
            if is_cfg_test(&attribute) && end == at + 2 {
                match item_end(&tokens, end) {
                    Some(end) => at = end,
                    None => {
                        problems.push(Problem {
                            line: line(&tokens[at]),
                            what: "cannot tell what this #[cfg(test)] belongs to".to_string(),
                        });
                        at = end;
                    }
                }
                continue;
            }
            // Comments for the documentation are attributes too.
            if !starts_with(&attribute, "doc") {
                look(attribute.stream(), problems);
            }
            at = end;
            continue;
        }
        if let Some((arguments, end)) = text_call(&tokens, at) {
            look_at_call(arguments, problems);
            at = end;
            continue;
        }
        match &tokens[at] {
            TokenTree::Group(group) => look(group.stream(), problems),
            TokenTree::Literal(literal) => problems.extend(chinese(literal)),
            TokenTree::Ident(_) | TokenTree::Punct(_) => {}
        }
        at += 1;
    }
}

/// The brackets of the attribute that starts here, and where it ends. An attribute
/// with a `!` is one token longer.
fn attribute(tokens: &[TokenTree], at: usize) -> Option<(Group, usize)> {
    if !is_punct(tokens.get(at), '#') {
        return None;
    }
    let brackets = at + 1 + usize::from(is_punct(tokens.get(at + 1), '!'));
    let group = group(tokens.get(brackets), Delimiter::Bracket)?;
    Some((group.clone(), brackets + 1))
}

fn is_cfg_test(attribute: &Group) -> bool {
    let tokens: Vec<TokenTree> = attribute.stream().into_iter().collect();
    let [name, condition] = tokens.as_slice() else {
        return false;
    };
    let condition = group(Some(condition), Delimiter::Parenthesis);
    is_ident(Some(name), "cfg")
        && condition.is_some_and(|condition| {
            let condition: Vec<TokenTree> = condition.stream().into_iter().collect();
            condition.len() == 1 && is_ident(condition.first(), "test")
        })
}

/// Where the item ends that starts here, with its other attributes. `None` when it is
/// not an item, such as a field or an arm of a `match`: what comes after one of those
/// would be left out too.
fn item_end(tokens: &[TokenTree], mut at: usize) -> Option<usize> {
    while let Some((_, end)) = attribute(tokens, at) {
        at = end;
    }
    if is_ident(tokens.get(at), "pub") {
        at += 1;
        if group(tokens.get(at), Delimiter::Parenthesis).is_some() {
            at += 1;
        }
    }
    let TokenTree::Ident(keyword) = tokens.get(at)? else {
        return None;
    };
    let next = tokens.get(at + 1);
    let has_body = match keyword.to_string().as_str() {
        "async" | "enum" | "extern" | "fn" | "impl" | "mod" | "struct" | "trait" | "unsafe" => true,
        // Can have braces before the end.
        "static" | "type" | "use" => false,
        "const" => ["async", "extern", "fn", "unsafe"]
            .iter()
            .any(|keyword| is_ident(next, keyword)),
        // These two are also names.
        "macro_rules" if is_punct(next, '!') => true,
        "union" if matches!(next, Some(TokenTree::Ident(_))) => true,
        _ => return None,
    };
    let is_end = |token: &TokenTree| {
        is_punct(Some(token), ';') || has_body && group(Some(token), Delimiter::Brace).is_some()
    };
    let length = tokens[at..].iter().position(is_end)?;
    Some(at + length + 1)
}

/// What is between the parentheses of the `text` or the `text_format!` that starts
/// here, and where it ends.
fn text_call(tokens: &[TokenTree], at: usize) -> Option<(Group, usize)> {
    let arguments = if is_ident(tokens.get(at), "text") {
        at + 1
    } else if is_ident(tokens.get(at), "text_format") && is_punct(tokens.get(at + 1), '!') {
        at + 2
    } else {
        return None;
    };
    let TokenTree::Group(group) = tokens.get(arguments)? else {
        return None;
    };
    let is_call = arguments == at + 2 || group.delimiter() == Delimiter::Parenthesis;
    (is_call && is_ours(&tokens[..at])).then(|| (group.clone(), arguments + 1))
}

/// Whether a name after these tokens is the one of ml-ui, and not a method, a new
/// function or something from another place.
fn is_ours(before: &[TokenTree]) -> bool {
    match before {
        [.., path, first, second] if is_punct(Some(first), ':') && is_punct(Some(second), ':') => {
            is_ident(Some(path), "ml_ui")
        }
        [.., last] => !is_punct(Some(last), '.') && !is_ident(Some(last), "fn"),
        [] => true,
    }
}

fn look_at_call(arguments: Group, problems: &mut Vec<Problem>) {
    let tokens: Vec<TokenTree> = arguments.stream().into_iter().collect();
    let Some(chinese_text) = string_argument(&tokens) else {
        look(arguments.stream(), problems);
        return;
    };
    let others = tokens.get(2..).unwrap_or_default();
    if let Some(english) = string_argument(others) {
        problems.extend(chinese(english));
        look(others[1..].iter().cloned().collect(), problems);
    } else {
        problems.push(Problem {
            line: chinese_text.span().start().line,
            what: format!("{} has no English text next to it", shown(chinese_text)),
        });
        look(others.iter().cloned().collect(), problems);
    }
}

/// The first argument, when it is a string and nothing else.
fn string_argument(arguments: &[TokenTree]) -> Option<&Literal> {
    let TokenTree::Literal(literal) = arguments.first()? else {
        return None;
    };
    let is_whole = arguments.len() == 1 || is_punct(arguments.get(1), ',');
    (is_whole && matches!(Lit::new(literal.clone()), Lit::Str(_))).then_some(literal)
}

fn chinese(literal: &Literal) -> Option<Problem> {
    value(literal).contains(is_chinese).then(|| Problem {
        line: literal.span().start().line,
        what: shown(literal),
    })
}

/// On one line.
fn shown(literal: &Literal) -> String {
    format!("{:?}", value(literal))
}

/// What the literal means: `\u{4e2d}` is a Chinese character too.
fn value(literal: &Literal) -> String {
    match Lit::new(literal.clone()) {
        Lit::Str(text) => text.value(),
        Lit::ByteStr(bytes) => String::from_utf8_lossy(&bytes.value()).into_owned(),
        Lit::CStr(text) => text.value().to_string_lossy().into_owned(),
        Lit::Char(character) => character.value().to_string(),
        _ => literal.to_string(),
    }
}

/// Also the punctuation. `…`, `—`, `×` and the like are in English texts too.
fn is_chinese(character: char) -> bool {
    matches!(character,
        '\u{3000}'..='\u{303f}'
        | '\u{3100}'..='\u{312f}'
        | '\u{31a0}'..='\u{31bf}'
        | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ffef}'
        | '\u{20000}'..='\u{3ffff}')
}

fn starts_with(group: &Group, name: &str) -> bool {
    is_ident(group.stream().into_iter().next().as_ref(), name)
}

fn group(token: Option<&TokenTree>, delimiter: Delimiter) -> Option<&Group> {
    match token {
        Some(TokenTree::Group(group)) if group.delimiter() == delimiter => Some(group),
        _ => None,
    }
}

fn is_ident(token: Option<&TokenTree>, name: &str) -> bool {
    matches!(token, Some(TokenTree::Ident(ident)) if ident == name)
}

fn is_punct(token: Option<&TokenTree>, sign: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == sign)
}

fn line(token: &TokenTree) -> usize {
    token.span().start().line
}
