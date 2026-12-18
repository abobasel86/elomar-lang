//! The Elomar-Lang formatter (`elomar fmt`).
//!
//! It works on tokens, not on the syntax tree, so comments stay exactly
//! where they are and the author's line breaks are kept. It rewrites only
//! whitespace and statement-ending semicolons:
//!
//! - indentation is 4 spaces per open `{`, `(` or `[`, plus one level for a
//!   line that continues an expression (after `=`, `+`, `&&`, `=>`, …, or
//!   starting with `.`);
//! - spacing follows one style: `a + b`, `f(x, y)`, `{ name: "Lina" }`,
//!   `0..10`, `!{ai, net}`, `xs[0]`, `-x`;
//! - `;` at the end of a line is removed (it is optional there);
//! - runs of blank lines become one, trailing spaces are removed, and the
//!   file ends with exactly one newline.
//!
//! Keywords keep the spelling they were written in (`fn` or `دالة`), unless
//! [`format_with`] is asked to write them all in one language; it then also
//! writes the built-in functions, types and methods in that language
//! (`print` or `اطبع`, `.length` or `.طول`) wherever that keeps the meaning.
//!
//! Every result is checked: if the formatted code would not produce the same
//! tokens as the input, nothing is changed and [`FormatError::Unsafe`] is
//! returned.

use elomar_diagnostics::Diagnostic;
use std::borrow::Cow;

use elomar_lexer::{StrPart, Token, TokenKind};

#[derive(Debug)]
pub enum FormatError {
    /// The code has lexical errors (e.g. an unterminated string).
    Lex(Vec<Diagnostic>),
    /// Formatting would change the program; nothing was changed.
    Unsafe,
}

const INDENT: &str = "    ";

/// The language to write every keyword in (`elomar fmt --keywords ar`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keywords {
    English,
    Arabic,
}

/// Formats a whole file.
pub fn format(src: &str) -> Result<String, FormatError> {
    format_with(src, None)
}

/// Formats a whole file, writing every keyword in `keywords` when given
/// (`fn` becomes `دالة`, or the other way round).
pub fn format_with(src: &str, keywords: Option<Keywords>) -> Result<String, FormatError> {
    let (tokens, diags) = elomar_lexer::tokens_with_comments(src);
    if !diags.is_empty() {
        return Err(FormatError::Lex(diags));
    }
    let out = Printer { src, keywords }.print(&tokens);
    if !same_program(src, &out) {
        return Err(FormatError::Unsafe);
    }
    Ok(match keywords {
        Some(lang) => convert_names(&out, lang).unwrap_or(out),
        None => out,
    })
}

/// `src` with every keyword and every built-in name written in `lang`, and
/// nothing else changed (see [`convert_keywords`]). A built-in name stays as
/// it is where the other spelling would mean something else (the program
/// has its own `نص`), or when the code does not parse. The website's
/// switch and the playground use it.
pub fn convert(src: &str, lang: Keywords) -> String {
    let kw = convert_keywords(src, lang);
    convert_names(&kw, lang).unwrap_or(kw)
}

/// Where `src` names built-in functions, constructors, types and methods;
/// `None` when it does not parse.
fn builtin_uses(src: &str) -> Option<Vec<elomar_ast::arabic::BuiltinUse>> {
    let (mut program, diags, mut uses) = elomar_parser::parse_recording(src);
    if diags
        .iter()
        .any(|d| d.severity == elomar_diagnostics::Severity::Error)
    {
        return None;
    }
    let opts = elomar_types::CheckOptions {
        require_main: false,
        ..Default::default()
    };
    let (_, members) = elomar_types::check_recording(&mut program, opts);
    uses.extend(members);
    uses.sort_by_key(|u| u.span.start);
    Some(uses)
}

/// `src` with its built-in names written in `lang`. `None` if the code does
/// not parse, or if the result would not name the same built-ins.
fn convert_names(src: &str, lang: Keywords) -> Option<String> {
    let uses = builtin_uses(src)?;
    let mut out = String::new();
    let mut at = 0;
    for u in &uses {
        let (start, end) = (u.span.start as usize, u.span.end as usize);
        let Some(written) = src.get(start..end) else {
            continue;
        };
        let is_name = matches!(
            elomar_lexer::lex(written).0.as_slice(),
            [
                Token {
                    kind: TokenKind::Ident(_),
                    ..
                },
                Token {
                    kind: TokenKind::Eof,
                    ..
                }
            ]
        );
        let Some(name) = u.spelling(lang == Keywords::Arabic) else {
            continue;
        };
        if start < at || !is_name || written == name {
            continue;
        }
        out.push_str(&src[at..start]);
        out.push_str(name);
        at = end;
    }
    out.push_str(&src[at..]);
    // The same built-ins, in the same order, must still be named.
    let after = builtin_uses(&out)?;
    let same = after.len() == uses.len()
        && after
            .iter()
            .zip(&uses)
            .all(|(a, b)| a.kind == b.kind && a.english == b.english);
    same.then_some(out)
}

/// Splits tokens into source lines (a multi-line block comment stays one
/// token on the line where it starts).
fn lines(tokens: &[Token]) -> Vec<Vec<&Token>> {
    let mut lines: Vec<Vec<&Token>> = vec![Vec::new()];
    for tok in tokens {
        match tok.kind {
            TokenKind::Newline => lines.push(Vec::new()),
            TokenKind::Eof => {}
            _ => lines.last_mut().expect("at least one line").push(tok),
        }
    }
    lines
}

fn is_opener(k: &TokenKind) -> bool {
    matches!(
        k,
        TokenKind::LBrace | TokenKind::LParen | TokenKind::LBracket
    )
}

fn is_closer(k: &TokenKind) -> bool {
    matches!(
        k,
        TokenKind::RBrace | TokenKind::RParen | TokenKind::RBracket
    )
}

/// Binary operators: spaced on both sides, and a line ending with one
/// continues on the next line.
fn is_binary(k: &TokenKind) -> bool {
    use TokenKind::*;
    matches!(
        k,
        Plus | Minus
            | Star
            | Slash
            | Percent
            | Div
            | EqEq
            | BangEq
            | Le
            | Ge
            | AndAnd
            | OrOr
            | Eq
            | PlusEq
            | MinusEq
            | StarEq
            | SlashEq
            | Arrow
            | FatArrow
    )
}

/// Operators that, at the start of a line, continue the previous line
/// (the lexer's rule): such a line is indented one more level.
fn starts_continuation(k: &TokenKind) -> bool {
    use TokenKind::*;
    matches!(
        k,
        OrOr | AndAnd
            | Plus
            | Star
            | Slash
            | Percent
            | Div
            | EqEq
            | BangEq
            | Lt
            | Le
            | Gt
            | Ge
            | DotDot
            | DotDotEq
    )
}

/// Whether a `-` or `!` after `prev` is a prefix operator.
fn starts_operand(prev: Option<&TokenKind>) -> bool {
    use TokenKind::*;
    match prev {
        None => true,
        Some(k) => {
            is_binary(k)
                || is_opener(k)
                || matches!(
                    k,
                    Comma
                        | Pipe
                        | Colon
                        | Semi
                        | Lt
                        | Gt
                        | Bang
                        | Return
                        | If
                        | While
                        | In
                        | Match
                        | Await
                        | Else
                        | DotDot
                        | DotDotEq
                        | DotDotDot
                )
        }
    }
}

struct Printer<'a> {
    src: &'a str,
    keywords: Option<Keywords>,
}

impl<'a> Printer<'a> {
    fn text(&self, tok: &Token) -> Cow<'a, str> {
        let s = &self.src[tok.span.start as usize..tok.span.end as usize];
        if let Some(lang) = self.keywords {
            if let Some(spelling) = spelling(&tok.kind, lang) {
                return Cow::Borrowed(spelling);
            }
            if let TokenKind::Template(parts) = &tok.kind {
                return Cow::Owned(template_keywords(s, parts, lang));
            }
        }
        if tok.kind == TokenKind::Comment && s.starts_with("//") {
            Cow::Borrowed(s.trim_end())
        } else {
            Cow::Borrowed(s)
        }
    }

    fn print(&self, tokens: &[Token]) -> String {
        let mut out = String::new();
        // One entry per open bracket: whether it added an indent level.
        // Only the outermost bracket left open by a line adds one, so
        // `f([` followed by items indents them once, not twice.
        // Per open bracket: whether it added an indent level, and the
        // indent of the line that opened it (where its closer lines up).
        let mut open: Vec<(bool, i32)> = Vec::new();
        let mut blank = false;
        let mut prev_last: Option<TokenKind> = None;
        let mut prev_opened = false;

        for line in lines(tokens) {
            let code = without_trailing_semis(&line);
            if code.is_empty() {
                blank = !out.is_empty();
                continue;
            }
            let leading_closers = code.iter().take_while(|t| is_closer(&t.kind)).count();
            let still_open = open.len().saturating_sub(leading_closers);
            let mut indent = if leading_closers > 0 && still_open < open.len() {
                open[still_open].1
            } else {
                open[..still_open]
                    .iter()
                    .filter(|(added, _)| *added)
                    .count() as i32
            };
            let continues = prev_last.as_ref().is_some_and(is_binary) && !prev_opened
                || code[0].kind == TokenKind::Dot
                || starts_continuation(&code[0].kind);
            if continues && leading_closers == 0 {
                indent += 1;
            }
            if blank {
                out.push('\n');
                blank = false;
            }
            for _ in 0..indent {
                out.push_str(INDENT);
            }
            out.push_str(&self.line(&code));
            out.push('\n');

            let mut lowest = open.len();
            for t in &code {
                if is_opener(&t.kind) {
                    open.push((false, indent));
                } else if is_closer(&t.kind) {
                    open.pop();
                    lowest = lowest.min(open.len());
                }
            }
            prev_opened = open.len() > lowest;
            if let Some(first_new) = open.get_mut(lowest) {
                first_new.0 = true;
            }
            prev_last = code
                .iter()
                .rev()
                .find(|t| t.kind != TokenKind::Comment)
                .map(|t| t.kind.clone());
        }
        out
    }

    /// One line's tokens joined with canonical spacing.
    fn line(&self, tokens: &[&Token]) -> String {
        let generic = type_brackets(tokens);
        let mut s = String::new();
        let mut in_effects = false;
        // Closure parameter bars alternate: the opening `|` has no space
        // after it, the closing one none before it: `|a, b| a + b`.
        let mut pipe_open = false;
        // A `|` right after a value is not a closure: it separates pattern
        // alternatives (`"Fri" | "Sat"`) and is spaced on both sides.
        let mut after_or_pipe = false;
        for (i, tok) in tokens.iter().enumerate() {
            let prev = i.checked_sub(1).map(|j| tokens[j]);
            let before_prev = i.checked_sub(2).map(|j| &tokens[j].kind);
            let around_type_args = (i > 0 && generic[i - 1], generic[i]);
            let or_pipe = tok.kind == TokenKind::Pipe
                && !pipe_open
                && prev.is_some_and(|p| {
                    matches!(
                        p.kind,
                        TokenKind::Str(_)
                            | TokenKind::Int(_)
                            | TokenKind::Float(_)
                            | TokenKind::Ident(_)
                            | TokenKind::RParen
                            | TokenKind::True
                            | TokenKind::False
                    )
                });
            let closing_pipe = tok.kind == TokenKind::Pipe && pipe_open;
            let after_opening_pipe = prev.is_some_and(|p| p.kind == TokenKind::Pipe) && pipe_open;
            if prev.is_some() && (or_pipe || after_or_pipe) {
                s.push(' ');
            } else if let Some(p) = prev
                && !closing_pipe
                && !after_opening_pipe
                && self.space_between(p, tok, before_prev, in_effects, around_type_args)
            {
                s.push(' ');
            }
            after_or_pipe = or_pipe;
            if tok.kind == TokenKind::Pipe && !or_pipe {
                pipe_open = !pipe_open;
            }
            // `!{ai, net}` and `use app.x.{a, b}` keep their braces tight.
            if tok.kind == TokenKind::LBrace
                && prev.is_some_and(|p| matches!(p.kind, TokenKind::Bang | TokenKind::Dot))
            {
                in_effects = true;
            } else if tok.kind == TokenKind::RBrace {
                in_effects = false;
            }
            s.push_str(&self.text(tok));
        }
        s
    }

    fn space_between(
        &self,
        prev: &Token,
        cur: &Token,
        before_prev: Option<&TokenKind>,
        in_effects: bool,
        (prev_is_type_bracket, cur_is_type_bracket): (bool, bool),
    ) -> bool {
        use TokenKind::*;
        let (p, c) = (&prev.kind, &cur.kind);

        if *c == Comment || *p == Comment {
            return true;
        }
        // Type arguments are tight: `List<Int>`, `ai.infer<T>(x)`.
        if cur_is_type_bracket {
            return false;
        }
        if prev_is_type_bracket && *p == Lt {
            return false;
        }
        // Prefix `-x` / `!x`: no space after the operator.
        if matches!(p, Minus | Bang) && starts_operand(before_prev) {
            return false;
        }
        match c {
            Comma | Semi | Colon | RParen | RBracket | Dot | Question => return false,
            RBrace => return !(in_effects || *p == LBrace),
            DotDot | DotDotEq => return false,
            _ => {}
        }
        match p {
            LParen | LBracket | Dot | DotDot | DotDotEq | DotDotDot => return false,
            LBrace => return !in_effects,
            Bang if *c == LBrace => return false,
            // Function types: `fn(Int) -> Int`.
            Fn if *c == LParen => return false,
            _ => {}
        }
        match c {
            // Calls and indexing: `f(x)`, `xs[0]`, `f(x)(y)`, `r?[0]`.
            LParen | LBracket => {
                let type_args_call = prev_is_type_bracket && *p == Gt;
                !(type_args_call || matches!(p, Ident(_) | RParen | RBracket | Question | SelfKw))
            }
            _ => true,
        }
    }
}

/// Marks the `<` and `>` that enclose type arguments. As in the parser, a
/// `<` after a name starts type arguments if a matching `>` closes a list
/// of type names and either the name is capitalized (`List<Int>`) or a `(`
/// follows (`ai.infer<T>(`); any other `<` or `>` is a comparison.
fn type_brackets(tokens: &[&Token]) -> Vec<bool> {
    use TokenKind::*;
    let mut marks = vec![false; tokens.len()];
    for i in 1..tokens.len() {
        // `impl<T: Describe>`: the brackets after `impl` are always a type's.
        let name = match &tokens[i - 1].kind {
            Ident(name) => name.as_str(),
            Impl => "Impl",
            _ => continue,
        };
        if tokens[i].kind != Lt || marks[i] {
            continue;
        }
        let mut depth = 0;
        let mut close = None;
        for (j, t) in tokens.iter().enumerate().skip(i) {
            match t.kind {
                Lt => depth += 1,
                Gt => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(j);
                        break;
                    }
                }
                // `fn(Int) -> Bool` is a type too.
                Ident(_) | Comma | Dot | Colon | Plus | Fn | LParen | RParen | Arrow => {}
                _ => break,
            }
        }
        let Some(close) = close else { continue };
        // `List<Int>`, or a built-in type with its Arabic name: `قائمة<صحيح>`.
        let capitalized = name.chars().next().is_some_and(char::is_uppercase)
            || elomar_ast::arabic::type_name(name).is_some();
        let called = tokens.get(close + 1).is_some_and(|t| t.kind == LParen);
        if capitalized || called {
            for (j, t) in tokens.iter().enumerate().take(close + 1).skip(i) {
                if matches!(t.kind, Lt | Gt) {
                    marks[j] = true;
                }
            }
        }
    }
    marks
}

/// The line's tokens without `;` at its end (before a trailing comment).
fn without_trailing_semis<'t>(line: &[&'t Token]) -> Vec<&'t Token> {
    let comment = line.last().filter(|t| t.kind == TokenKind::Comment);
    let mut code: Vec<&Token> = line
        .iter()
        .copied()
        .take(line.len() - usize::from(comment.is_some()))
        .collect();
    while code.last().is_some_and(|t| t.kind == TokenKind::Semi) {
        code.pop();
    }
    code.extend(comment);
    code
}

/// `src` with every keyword written in `lang` and nothing else changed:
/// spacing, comments and strings stay as they are (keywords inside a
/// string's `{...}` change too). Code with lexical errors is returned as is.
/// The website's keyword switch uses it on lesson code.
pub fn convert_keywords(src: &str, lang: Keywords) -> String {
    let (_, diags) = elomar_lexer::lex(src);
    if diags.is_empty() {
        code_keywords(src, lang)
    } else {
        src.to_string()
    }
}

/// How a keyword token is written in `lang`.
fn spelling(kind: &TokenKind, lang: Keywords) -> Option<&'static str> {
    elomar_lexer::keyword_spellings(kind).map(|(en, ar)| match lang {
        Keywords::English => en,
        Keywords::Arabic => ar,
    })
}

/// A string literal `text` with the keywords inside its `{...}` parts
/// written in `lang`: `"{self.name}"` becomes `"{هذا.name}"`.
fn template_keywords(text: &str, parts: &[StrPart], lang: Keywords) -> String {
    let mut out = String::new();
    let mut at = 0;
    for part in parts {
        if let StrPart::Code { src, offset } = part
            && text.get(*offset..offset + src.len()) == Some(src.as_str())
        {
            out.push_str(&text[at..*offset]);
            out.push_str(&code_keywords(src, lang));
            at = offset + src.len();
        }
    }
    out.push_str(&text[at..]);
    out
}

/// `code` with every keyword written in `lang`, including in nested strings.
fn code_keywords(code: &str, lang: Keywords) -> String {
    let (tokens, _) = elomar_lexer::lex(code);
    let mut out = String::new();
    let mut at = 0;
    for tok in &tokens {
        let (start, end) = (tok.span.start as usize, tok.span.end as usize);
        let replaced = match &tok.kind {
            TokenKind::Template(parts) => Some(template_keywords(&code[start..end], parts, lang)),
            kind => spelling(kind, lang).map(str::to_string),
        };
        if let Some(r) = replaced {
            out.push_str(&code[at..start]);
            out.push_str(&r);
            at = end;
        }
    }
    out.push_str(&code[at..]);
    out
}

/// Whether `a` and `b` lex to the same program: the same tokens, where a
/// `;` and a statement-ending line break count as the same separator.
fn same_program(a: &str, b: &str) -> bool {
    fn shape(src: &str) -> Option<Vec<TokenKind>> {
        let (tokens, diags) = elomar_lexer::lex(src);
        if !diags.is_empty() {
            return None;
        }
        let mut out: Vec<TokenKind> = Vec::new();
        for t in tokens {
            let k = match t.kind {
                TokenKind::Semi => TokenKind::Newline,
                // `{self.n}` and `{هذا.n}` in a string are the same code.
                TokenKind::Template(parts) => TokenKind::Template(
                    parts
                        .into_iter()
                        .map(|p| match p {
                            StrPart::Code { src, .. } => StrPart::Code {
                                src: code_keywords(&src, Keywords::English),
                                offset: 0,
                            },
                            lit => lit,
                        })
                        .collect(),
                ),
                k => k,
            };
            let sep = k == TokenKind::Newline;
            let after_sep_or_open = out
                .last()
                .is_none_or(|l| *l == TokenKind::Newline || *l == TokenKind::LBrace);
            if sep && after_sep_or_open {
                continue;
            }
            if matches!(k, TokenKind::RBrace | TokenKind::Eof)
                && out.last() == Some(&TokenKind::Newline)
            {
                out.pop();
            }
            out.push(k);
        }
        Some(out)
    }
    shape(a).is_some() && shape(a) == shape(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(src: &str) -> String {
        let out = format(src).unwrap();
        assert_eq!(format(&out).unwrap(), out, "formatting must be idempotent");
        out
    }

    #[test]
    fn indentation_and_spacing() {
        let src = "fn  main( ){\nlet x=1+2*3;\n  if x>2{print( \"big\" ,x )}\nelse{\n        print(-x)\n}\n}\n";
        assert_eq!(
            fmt(src),
            "fn main() {\n    let x = 1 + 2 * 3\n    if x > 2 { print(\"big\", x) }\n    else {\n        print(-x)\n    }\n}\n"
        );
    }

    #[test]
    fn if_as_a_value() {
        assert_eq!(
            fmt("let k=if x>2{\"big\"}else if x<0{\"neg\"}else{\"small\"}
let n = if ok {
1
} else {
2
}
"),
            "let k = if x > 2 { \"big\" } else if x < 0 { \"neg\" } else { \"small\" }
let n = if ok {
    1
} else {
    2
}
"
        );
    }

    #[test]
    fn default_values() {
        assert_eq!(
            fmt("fn f(a:Int,b:Int=-2,c:List<Int> =[])->Int{\nreturn a\n}\n"),
            "fn f(a: Int, b: Int = -2, c: List<Int> = []) -> Int {\n    return a\n}\n"
        );
    }

    #[test]
    fn record_update() {
        assert_eq!(
            fmt("let q={... p,age:5}\nlet r = {\n...-p . q\nage : 1\n}\n"),
            "let q = { ...p, age: 5 }\nlet r = {\n    ...-p.q\n    age: 1\n}\n"
        );
    }

    #[test]
    fn records_lists_maps_and_ranges() {
        assert_eq!(
            fmt(
                "let r={name:\"Lina\",tags:[1,2]}\nlet m=[\"a\":1]\nlet e=[:]\nfor i in 0 .. 10 {}\nlet t: Map<String,Int> = [:]\n"
            ),
            "let r = { name: \"Lina\", tags: [1, 2] }\nlet m = [\"a\": 1]\nlet e = [:]\nfor i in 0..10 {}\nlet t: Map<String, Int> = [:]\n"
        );
    }

    #[test]
    fn effects_generics_and_try() {
        assert_eq!(
            fmt(
                "pub async fn f(q:String)->Result<T,AIError>!{ ai , net }{\nreturn await ai.infer<T>(\"m\",\"i\",q,timeout:10s)\n}\nfn g() -> Option<Int> {\nlet v=xs.first()?\nreturn Some(v)\n}\n"
            ),
            "pub async fn f(q: String) -> Result<T, AIError> !{ai, net} {\n    return await ai.infer<T>(\"m\", \"i\", q, timeout: 10s)\n}\nfn g() -> Option<Int> {\n    let v = xs.first()?\n    return Some(v)\n}\n"
        );
    }

    #[test]
    fn impl_with_bounds() {
        assert_eq!(
            fmt("impl < T : Describe + Size > Size for Box < T > {
}
impl<T> Stack<T> {
}
"),
            "impl<T: Describe + Size> Size for Box<T> {
}
impl<T> Stack<T> {
}
"
        );
    }

    #[test]
    fn named_imports_are_tight() {
        assert_eq!(
            fmt("use app.students.{ Student ,average }\n"),
            "use app.students.{Student, average}\n"
        );
    }

    #[test]
    fn function_types_in_type_arguments() {
        assert_eq!(
            fmt("var fs: List<fn() -> Int> = []
let m: Map<String, fn(Int, Int) -> Bool> = [:]
"),
            "var fs: List<fn() -> Int> = []
let m: Map<String, fn(Int, Int) -> Bool> = [:]
"
        );
        assert_eq!(
            fmt("let ok = a<f(b) && c>d
"),
            "let ok = a < f(b) && c > d
"
        );
    }

    #[test]
    fn comparisons_versus_type_arguments() {
        assert_eq!(fmt("let ok = a<b && c>d\n"), "let ok = a < b && c > d\n");
        assert_eq!(
            fmt("let xs : List < List<Int> > = []\nlet r = json.parse < Map<String,Int> > (t)\n"),
            "let xs: List<List<Int>> = []\nlet r = json.parse<Map<String, Int>>(t)\n"
        );
        // Closing type brackets before `)`, `,`, `{` and `!{`.
        let sig = "fn f(m: Map<String, Item>, xs: List<Int>) -> Result<List<Int>, String> {\n}\nfn g() -> List<Int> !{io} {\n}\n";
        assert_eq!(fmt(sig), sig);
    }

    #[test]
    fn comments_and_blank_lines() {
        let src = "// header\n\n\n\nfn main() {   // trailing\n    /* block\n       comment */\n    print(1);   \n\n\n    print(2) // two\n}\n\n\n";
        assert_eq!(
            fmt(src),
            "// header\n\nfn main() { // trailing\n    /* block\n       comment */\n    print(1)\n\n    print(2) // two\n}\n"
        );
    }

    #[test]
    fn continuation_lines() {
        assert_eq!(
            fmt(
                "fn f() -> Int {\nlet total = a +\nb\nlet s = xs\n.sorted()\nreturn match x {\nOk(v) =>\nv\n_ => 0\n}\n}\n"
            ),
            "fn f() -> Int {\n    let total = a +\n        b\n    let s = xs\n        .sorted()\n    return match x {\n        Ok(v) =>\n            v\n        _ => 0\n    }\n}\n"
        );
    }

    #[test]
    fn multi_line_calls_and_literals() {
        assert_eq!(
            fmt("let xs = [\n1,\n2\n]\nprint(\nf(1),\n  g(2)\n)\n"),
            "let xs = [\n    1,\n    2\n]\nprint(\n    f(1),\n    g(2)\n)\n"
        );
    }

    #[test]
    fn closures_and_function_types() {
        assert_eq!(
            fmt(
                "fn apply(f:fn ( Int )->Int)->Int{\nreturn f(1)\n}\nlet g = xs.map( | x | x*2 )\nlet n = xs.sort_by(|x|- x)\nlet h = |a,b|a+b\nlet k = || 1\n"
            ),
            "fn apply(f: fn(Int) -> Int) -> Int {\n    return f(1)\n}\nlet g = xs.map(|x| x * 2)\nlet n = xs.sort_by(|x| -x)\nlet h = |a, b| a + b\nlet k = || 1\n"
        );
    }

    #[test]
    fn semicolons_between_statements_stay() {
        assert_eq!(fmt("let a = 1;let b = 2;\n"), "let a = 1; let b = 2\n");
    }

    #[test]
    fn arabic_code() {
        assert_eq!(
            fmt(
                "fn التقدير(الدرجة:Int)->String{\nreturn match الدرجة>=90{\ntrue=>\"ممتاز\"\nfalse=>\"جيد\"\n}\n}\n"
            ),
            "fn التقدير(الدرجة: Int) -> String {\n    return match الدرجة >= 90 {\n        true => \"ممتاز\"\n        false => \"جيد\"\n    }\n}\n"
        );
    }

    #[test]
    fn built_in_names_switch_where_the_meaning_stays() {
        let src = "type R = { length: Int }
fn max(a: Int) -> Int {
    return a
}
fn main() {
    var xs: List<Int> = [1]
    xs.push(2)
    let r: R = { length: 3 }
    print(xs.length, r.length, max(5), Some(1), \"{xs.length}\")
    let مطلق = 4
    print(abs(-1) + مطلق)
}
";
        let ar = convert(src, Keywords::Arabic);
        assert_eq!(
            ar,
            "نوع R = { length: صحيح }
دالة max(a: صحيح) -> صحيح {
    أرجع a
}
دالة main() {
    متغير xs: قائمة<صحيح> = [1]
    xs.أضف(2)
    ليكن r: R = { length: 3 }
    اطبع(xs.طول, r.length, max(5), قيمة(1), \"{xs.طول}\")
    ليكن مطلق = 4
    اطبع(abs(-1) + مطلق)
}
"
        );
        assert_eq!(convert(&ar, Keywords::English), src);
        // Code that does not parse: only the keywords change.
        assert_eq!(
            convert("fn f( { print(1)", Keywords::Arabic),
            "دالة f( { print(1)"
        );
    }

    #[test]
    fn arabic_keywords_keep_their_spelling_or_switch() {
        let mixed = "دالة   ف(س:Int)->Bool{
return س>0
}
fn g() {
    ليكن ب = 1
}
";
        assert_eq!(
            fmt(mixed),
            "دالة ف(س: Int) -> Bool {
    return س > 0
}
fn g() {
    ليكن ب = 1
}
"
        );
        let ar = format_with(mixed, Some(Keywords::Arabic)).unwrap();
        assert_eq!(
            ar,
            "دالة ف(س: صحيح) -> منطقي {
    أرجع س > 0
}
دالة g() {
    ليكن ب = 1
}
"
        );
        let en = format_with(&ar, Some(Keywords::English)).unwrap();
        assert_eq!(
            en,
            "fn ف(س: Int) -> Bool {
    return س > 0
}
fn g() {
    let ب = 1
}
"
        );
        assert_eq!(format_with(&en, Some(Keywords::Arabic)).unwrap(), ar);

        // Inside `{...}` of a string too, also nested; text stays as it is.
        let src = "fn f(self) -> String {
    return \"if {self.n} {if true { \"in {self.m}\" } else { \"\" }}\"
}
";
        let ar = format_with(src, Some(Keywords::Arabic)).unwrap();
        assert_eq!(
            ar,
            "دالة f(هذا) -> String {
    أرجع \"if {هذا.n} {إذا صح { \"in {هذا.m}\" } وإلا { \"\" }}\"
}
"
        );
        assert_eq!(format_with(&ar, Some(Keywords::English)).unwrap(), src);
    }

    #[test]
    fn convert_keywords_changes_only_keywords() {
        let src = "fn main() {   // fn stays in comments
  let s = \"for {true}\"
}
";
        let ar = convert_keywords(src, Keywords::Arabic);
        assert_eq!(
            ar,
            "دالة main() {   // fn stays in comments
  ليكن s = \"for {صح}\"
}
"
        );
        assert_eq!(convert_keywords(&ar, Keywords::English), src);
        assert_eq!(
            convert_keywords("let s = \"open", Keywords::Arabic),
            "let s = \"open"
        );
    }

    #[test]
    fn arabic_type_names_take_type_arguments() {
        assert_eq!(
            fmt("let xs : قائمة < صحيح > = []
fn f() -> نتيجة<صحيح,نص> {
}
"),
            "let xs: قائمة<صحيح> = []
fn f() -> نتيجة<صحيح, نص> {
}
"
        );
    }

    #[test]
    fn lexical_errors_are_reported() {
        assert!(matches!(
            format("let s = \"open\n"),
            Err(FormatError::Lex(_))
        ));
    }

    #[test]
    fn continuation_lines_and_nested_brackets() {
        assert_eq!(
            fmt("fn f(s: String) -> Bool {
let ok = s.contains(\"a\")
|| s.contains(\"b\")
&& s.length > 2
return ok
}
"),
            "fn f(s: String) -> Bool {
    let ok = s.contains(\"a\")
        || s.contains(\"b\")
        && s.length > 2
    return ok
}
"
        );
        // Two brackets opened on one line indent their contents once.
        assert_eq!(
            fmt("fn main() {
let xs = f([
1,
2
])
print(xs)
}
"),
            "fn main() {
    let xs = f([
        1,
        2
    ])
    print(xs)
}
"
        );
    }

    #[test]
    fn pattern_alternatives_are_spaced() {
        assert_eq!(
            fmt(
                "fn f(d: String) -> Int {\nreturn match d {\n\"Fri\"|\"Sat\" => 1\n_ => xs.map(|x| x + 1).length\n}\n}\n"
            ),
            "fn f(d: String) -> Int {\n    return match d {\n        \"Fri\" | \"Sat\" => 1\n        _ => xs.map(|x| x + 1).length\n    }\n}\n"
        );
    }

    #[test]
    fn closers_line_up_with_their_opening_line() {
        assert_eq!(
            fmt("fn main() {
print(match x {
1 => \"a\"
_ => \"b\"
}, y)
}
"),
            "fn main() {
    print(match x {
        1 => \"a\"
        _ => \"b\"
    }, y)
}
"
        );
    }
}
