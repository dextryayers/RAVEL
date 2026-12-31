//! Multi-language rendering of experimental pseudocode text (PLAN-2 P2-04).
//!
//! The input is the exact C-like text produced by [`super::decompile_native`].
//! Conversion is a structural text transformation only: it never re-lifts
//! assembly, never invents statements, and preserves unknown lines as
//! comments so nothing is silently dropped. Output is a reading aid and is
//! labeled experimental by every caller.

use shared_types::RavelError;
use std::collections::HashSet;
use std::fmt::Write as _;

/// Target language for pseudocode conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetLanguage {
    /// C rendering.
    C,
    /// C++ rendering.
    Cpp,
    /// Rust rendering.
    Rust,
    /// Python rendering.
    Python,
    /// Go rendering.
    Go,
    /// Ruby rendering.
    Ruby,
}

impl TargetLanguage {
    /// Parse a language id (`c`, `cpp`, `rust`, `python`, `go`, `ruby` and
    /// common aliases). Unknown ids return `None`.
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "c" => Some(Self::C),
            "cpp" | "c++" | "cxx" => Some(Self::Cpp),
            "rust" | "rs" => Some(Self::Rust),
            "python" | "py" => Some(Self::Python),
            "go" | "golang" => Some(Self::Go),
            "ruby" | "rb" => Some(Self::Ruby),
            _ => None,
        }
    }

    /// Stable lowercase id used on the wire.
    pub fn id(self) -> &'static str {
        match self {
            Self::C => "c",
            Self::Cpp => "cpp",
            Self::Rust => "rust",
            Self::Python => "python",
            Self::Go => "go",
            Self::Ruby => "ruby",
        }
    }

    /// Display label for headers.
    pub fn label(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cpp => "C++",
            Self::Rust => "Rust",
            Self::Python => "Python",
            Self::Go => "Go",
            Self::Ruby => "Ruby",
        }
    }

    fn comment_prefix(self) -> &'static str {
        match self {
            Self::C | Self::Cpp | Self::Rust | Self::Go => "//",
            Self::Python | Self::Ruby => "#",
        }
    }

    fn indent(self) -> &'static str {
        match self {
            Self::C | Self::Cpp | Self::Go => "    ",
            Self::Rust => "    ",
            Self::Python => "    ",
            Self::Ruby => "  ",
        }
    }

    fn script_style(self) -> bool {
        matches!(self, Self::Python | Self::Ruby)
    }
}

#[derive(Debug)]
enum Line {
    Blank,
    Comment(String),
    BlockComment(String),
    Assign { lhs: String, rhs: String },
    Store { dst: String, src: String },
    Call(String),
    Return(Option<String>),
    Goto { cond: Option<String>, target: String },
    SideEffect(String),
    Other(String),
}

/// Maximum pseudocode input accepted by the converter (PLAN-2 MCV-9).
pub const MAX_CONVERT_INPUT_BYTES: usize = 1_048_576;

fn internal(err: std::fmt::Error) -> RavelError {
    RavelError::Internal {
        bug: err.to_string(),
    }
}

fn classify(raw: &str) -> Line {
    let line = raw.trim();
    if line.is_empty() || line == "}" {
        return Line::Blank;
    }
    if let Some(rest) = line.strip_prefix("/* side effect:") {
        let inner = rest.trim().trim_end_matches("*/").trim();
        return Line::SideEffect(inner.to_string());
    }
    if line.starts_with("// block ") {
        return Line::BlockComment(line.to_string());
    }
    if line.starts_with("//") || line.starts_with("/*") {
        return Line::Comment(line.to_string());
    }
    if let Some(rest) = line.strip_prefix("if (") {
        if let Some(idx) = rest.find(") goto ") {
            let cond = rest[..idx].trim().to_string();
            let target = rest[idx + 7..].trim().trim_end_matches(';').trim().to_string();
            return Line::Goto {
                cond: Some(cond),
                target,
            };
        }
    }
    if let Some(rest) = line.strip_prefix("goto ") {
        return Line::Goto {
            cond: None,
            target: rest.trim().trim_end_matches(';').trim().to_string(),
        };
    }
    if line == "return" || line == "return;" {
        return Line::Return(None);
    }
    if let Some(rest) = line.strip_prefix("return ") {
        let value = rest.trim().trim_end_matches(';').trim();
        return Line::Return(if value.is_empty() {
            None
        } else {
            Some(value.to_string())
        });
    }
    if let Some(rest) = line.strip_prefix("call ") {
        return Line::Call(rest.trim().trim_end_matches(';').trim().to_string());
    }
    if let Some(idx) = line.find(" = ") {
        let lhs = line[..idx].trim().to_string();
        let rhs = line[idx + 3..].trim().trim_end_matches(';').trim().to_string();
        if let Some(dst) = lhs.strip_prefix('*') {
            return Line::Store {
                dst: dst.trim().to_string(),
                src: rhs,
            };
        }
        return Line::Assign { lhs, rhs };
    }
    Line::Other(line.to_string())
}

fn strip_call(expr: &str) -> &str {
    expr.strip_prefix("call ").unwrap_or(expr).trim()
}

fn is_simple_ident(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    }
}

/// Convert one leading dereference in an expression for targets without a
/// pointer-dereference operator. Other targets keep the operator.
fn convert_expr(expr: &str, language: TargetLanguage) -> String {
    let expr = strip_call(expr);
    if let Some(rest) = expr.strip_prefix('*') {
        let rest = rest.trim();
        return match language {
            TargetLanguage::Rust => format!("unsafe {{ *{rest} }}"),
            TargetLanguage::Python | TargetLanguage::Ruby => format!("deref({rest})"),
            _ => expr.to_string(),
        };
    }
    expr.to_string()
}

fn block_label(comment_line: &str) -> Option<String> {
    let rest = comment_line.strip_prefix("// block ")?;
    let id = rest.trim().trim_end_matches(';');
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
        Some(format!("b{id}"))
    } else {
        None
    }
}

struct RenderCtx {
    declared: HashSet<String>,
    referenced: HashSet<String>,
    uses_helpers: bool,
}

fn render_line(
    line: &Line,
    language: TargetLanguage,
    ctx: &mut RenderCtx,
    out: &mut String,
) -> Result<(), std::fmt::Error> {
    let indent = language.indent();
    let prefix = language.comment_prefix();
    let semi = if language.script_style() { "" } else { ";" };
    match line {
        Line::Blank => Ok(()),
        Line::Comment(text) => {
            if language.script_style() {
                let converted = text.strip_prefix("//").unwrap_or(text).trim_start();
                writeln!(out, "{indent}{prefix} {converted}")
            } else {
                writeln!(out, "{indent}{text}")
            }
        }
        Line::BlockComment(text) => {
            if matches!(language, TargetLanguage::C | TargetLanguage::Cpp | TargetLanguage::Go) {
                if let Some(label) = block_label(text) {
                    if ctx.referenced.contains(&label) {
                        writeln!(out, "{label}:")?;
                    }
                }
            }
            if language.script_style() {
                let converted = text.strip_prefix("//").unwrap_or(text).trim_start();
                writeln!(out, "{indent}{prefix} {converted}")
            } else {
                writeln!(out, "{indent}{text}")
            }
        }
        Line::Assign { lhs, rhs } => {
            let value = convert_expr(rhs, language);
            match language {
                TargetLanguage::C | TargetLanguage::Cpp | TargetLanguage::Python | TargetLanguage::Ruby => {
                    writeln!(out, "{indent}{lhs} = {value}{semi}")
                }
                TargetLanguage::Go => {
                    if is_simple_ident(lhs) && ctx.declared.insert(lhs.clone()) {
                        writeln!(out, "{indent}{lhs} := {value};")
                    } else {
                        writeln!(out, "{indent}{lhs} = {value};")
                    }
                }
                TargetLanguage::Rust => {
                    if is_simple_ident(lhs) && ctx.declared.insert(lhs.clone()) {
                        writeln!(out, "{indent}let mut {lhs} = {value};")
                    } else {
                        writeln!(out, "{indent}{lhs} = {value};")
                    }
                }
            }
        }
        Line::Store { dst, src } => {
            ctx.uses_helpers = true;
            let value = convert_expr(src, language);
            match language {
                TargetLanguage::C | TargetLanguage::Cpp | TargetLanguage::Go => {
                    writeln!(out, "{indent}*{dst} = {value};")
                }
                TargetLanguage::Rust => writeln!(out, "{indent}unsafe {{ *{dst} = {value}; }}"),
                TargetLanguage::Python | TargetLanguage::Ruby => {
                    writeln!(out, "{indent}store({dst}, {value})")
                }
            }
        }
        Line::Call(expr) => {
            let value = convert_expr(expr, language);
            writeln!(out, "{indent}{value}{semi}")
        }
        Line::Return(value) => match value {
            Some(value) => writeln!(out, "{indent}return {}{semi}", convert_expr(value, language)),
            None => writeln!(out, "{indent}return{semi}"),
        },
        Line::Goto { cond, target } => {
            match language {
                TargetLanguage::C | TargetLanguage::Cpp | TargetLanguage::Go => match cond {
                    Some(cond) => writeln!(out, "{indent}if ({cond}) goto {target};"),
                    None => writeln!(out, "{indent}goto {target};"),
                },
                _ => match cond {
                    Some(cond) => writeln!(out, "{indent}{prefix} if ({cond}) goto {target}"),
                    None => writeln!(out, "{indent}{prefix} goto {target}"),
                },
            }
        }
        Line::SideEffect(raw) => writeln!(out, "{indent}{prefix} side effect: {raw}"),
        Line::Other(raw) => writeln!(out, "{indent}{prefix} unconverted: {raw}"),
    }
}

/// Convert one experimental pseudocode function text to a target language.
///
/// The conversion is structural only (MCV-1..MCV-9 in PLAN-2). Unknown
/// lines are preserved as comments. Empty input is a typed parse error.
pub fn convert_pseudocode(
    text: &str,
    language: TargetLanguage,
) -> Result<String, RavelError> {
    if text.trim().is_empty() {
        return Err(RavelError::Parse {
            kind: "pseudocode".to_string(),
            offset: None,
            msg: "empty pseudocode text".to_string(),
        });
    }
    if text.len() > MAX_CONVERT_INPUT_BYTES {
        return Err(RavelError::Parse {
            kind: "pseudocode".to_string(),
            offset: None,
            msg: format!("pseudocode input exceeds {MAX_CONVERT_INPUT_BYTES} bytes"),
        });
    }
    let mut function_name = "sub_unknown".to_string();
    let mut lines: Vec<Line> = Vec::new();
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with("/* RAVEL native decompiler") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("function ") {
            if let Some(paren) = rest.find('(') {
                function_name = rest[..paren].trim().to_string();
            }
            continue;
        }
        lines.push(classify(raw));
    }
    let mut referenced: HashSet<String> = HashSet::new();
    for line in &lines {
        if let Line::Goto { target, .. } = line {
            referenced.insert(target.clone());
        }
    }

    let prefix = language.comment_prefix();
    let helpers_note = lines.iter().any(|line| {
        matches!(line, Line::Store { .. })
            || matches!(line, Line::Assign { rhs, .. } if rhs.trim_start().starts_with('*'))
    });
    let mut out = String::new();
    writeln!(out, "{prefix} RAVEL conversion: {} (experimental)", language.label()).map_err(internal)?;
    writeln!(out, "{prefix} Structural rendering of recovered pseudocode. Not recompilation output.").map_err(internal)?;
    if helpers_note {
        writeln!(out, "{prefix} Dereference/store may use unsafe or helper placeholders; see PLAN-2 MCV-5.").map_err(internal)?;
    }

    let mut ctx = RenderCtx {
        declared: HashSet::new(),
        referenced,
        uses_helpers: helpers_note,
    };
    let _ = ctx.uses_helpers;

    match language {
        TargetLanguage::C => writeln!(out, "void {function_name}(void) {{").map_err(internal)?,
        TargetLanguage::Cpp => writeln!(out, "void {function_name}() {{").map_err(internal)?,
        TargetLanguage::Rust => writeln!(out, "fn {function_name}() {{").map_err(internal)?,
        TargetLanguage::Go => writeln!(out, "func {function_name}() {{").map_err(internal)?,
        TargetLanguage::Python => writeln!(out, "def {function_name}():").map_err(internal)?,
        TargetLanguage::Ruby => writeln!(out, "def {function_name}").map_err(internal)?,
    }
    let mut body_lines = 0usize;
    for line in &lines {
        let before = out.len();
        render_line(line, language, &mut ctx, &mut out).map_err(internal)?;
        if out.len() > before {
            body_lines += 1;
        }
    }
    if body_lines == 0 {
        let indent = language.indent();
        match language {
            TargetLanguage::Python => writeln!(out, "{indent}pass").map_err(internal)?,
            _ => writeln!(out, "{indent}{prefix} empty recovered body").map_err(internal)?,
        }
    }
    match language {
        TargetLanguage::C | TargetLanguage::Cpp | TargetLanguage::Rust | TargetLanguage::Go => {
            writeln!(out, "}}").map_err(internal)?;
        }
        TargetLanguage::Ruby => writeln!(out, "end").map_err(internal)?,
        TargetLanguage::Python => {}
    }
    validate_rendered(&out, language)?;
    Ok(out)
}

/// MCV-9 sanity check: delimiters balance outside strings and comments,
/// and no string or block comment is left unterminated. Iterative scan,
/// so deeply nested expressions cannot overflow the call stack.
fn validate_rendered(output: &str, language: TargetLanguage) -> Result<(), RavelError> {
    #[derive(PartialEq)]
    enum Mode {
        Normal,
        LineComment,
        BlockComment,
        Str(char),
    }
    let mut mode = Mode::Normal;
    let mut stack: Vec<char> = Vec::new();
    let mut chars = output.chars().peekable();
    let fail = |msg: &str| RavelError::Parse {
        kind: "converted".to_string(),
        offset: None,
        msg: format!("{msg} in {} output", language.label()),
    };
    while let Some(c) = chars.next() {
        match mode {
            Mode::LineComment => {
                if c == '\n' {
                    mode = Mode::Normal;
                }
            }
            Mode::BlockComment => {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    mode = Mode::Normal;
                }
            }
            Mode::Str(quote) => {
                if c == '\\' {
                    chars.next();
                } else if c == quote {
                    mode = Mode::Normal;
                }
            }
            Mode::Normal => {
                let next = chars.peek().copied();
                if c == '/' && next == Some('/') {
                    chars.next();
                    mode = Mode::LineComment;
                } else if c == '/' && next == Some('*') {
                    chars.next();
                    mode = Mode::BlockComment;
                } else if c == '#' && language.script_style() {
                    mode = Mode::LineComment;
                } else if c == '"' || c == '\'' {
                    mode = Mode::Str(c);
                } else if matches!(c, '(' | '{' | '[') {
                    stack.push(c);
                } else if matches!(c, ')' | '}' | ']') {
                    let expected = match c {
                        ')' => '(',
                        '}' => '{',
                        _ => '[',
                    };
                    if stack.pop() != Some(expected) {
                        return Err(fail("unbalanced delimiters"));
                    }
                }
            }
        }
    }
    if mode != Mode::Normal {
        return Err(fail("unterminated string or comment"));
    }
    if !stack.is_empty() {
        return Err(fail("unbalanced delimiters"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "/* RAVEL native decompiler: experimental M1-M5 */\n\
        function sub_401000() {\n\
        \x20 // block 0\n\
        \x20 v0 = *v1;\n\
        \x20 v2 = call foo(v0);\n\
        \x20 *v3 = v2;\n\
        \x20 if (v2 == 0) goto b1;\n\
        \x20 // block 1\n\
        \x20 return v2;\n\
        }\n";

    fn convert(language: TargetLanguage) -> String {
        convert_pseudocode(SAMPLE, language).expect("conversion")
    }

    #[test]
    fn language_ids_round_trip() {
        for (id, language) in [
            ("c", TargetLanguage::C),
            ("cpp", TargetLanguage::Cpp),
            ("c++", TargetLanguage::Cpp),
            ("rust", TargetLanguage::Rust),
            ("python", TargetLanguage::Python),
            ("go", TargetLanguage::Go),
            ("ruby", TargetLanguage::Ruby),
        ] {
            assert_eq!(TargetLanguage::from_id(id), Some(language), "{id}");
            assert_eq!(TargetLanguage::from_id(language.id()), Some(language));
        }
        assert_eq!(TargetLanguage::from_id("java"), None);
    }

    #[test]
    fn c_rendering_keeps_calls_labels_and_deref() {
        let out = convert(TargetLanguage::C);
        assert!(out.contains("void sub_401000(void)"), "{out}");
        assert!(out.contains("v0 = *v1;"), "{out}");
        assert!(out.contains("v2 = foo(v0);"), "{out}");
        assert!(out.contains("*v3 = v2;"), "{out}");
        assert!(out.contains("b1:"), "{out}");
        assert!(out.contains("goto b1;"), "{out}");
        assert!(out.contains("return v2;"), "{out}");
    }

    #[test]
    fn cpp_rendering_uses_empty_parameter_list() {
        let out = convert(TargetLanguage::Cpp);
        assert!(out.contains("void sub_401000()"), "{out}");
        assert!(out.contains("v2 = foo(v0);"), "{out}");
    }

    #[test]
    fn rust_rendering_introduces_let_mut_and_unsafe_deref() {
        let out = convert(TargetLanguage::Rust);
        assert!(out.contains("fn sub_401000()"), "{out}");
        assert!(out.contains("let mut v0 = unsafe { *v1 };"), "{out}");
        assert!(out.contains("let mut v2 = foo(v0);"), "{out}");
        assert!(out.contains("unsafe { *v3 = v2; }"), "{out}");
        assert!(out.contains("// if (v2 == 0) goto b1"), "{out}");
        assert!(out.ends_with("}\n"), "{out}");
    }

    #[test]
    fn python_rendering_uses_helpers_and_comments() {
        let out = convert(TargetLanguage::Python);
        assert!(out.contains("def sub_401000():"), "{out}");
        assert!(out.contains("v0 = deref(v1)"), "{out}");
        assert!(out.contains("v2 = foo(v0)"), "{out}");
        assert!(out.contains("store(v3, v2)"), "{out}");
        assert!(out.contains("# if (v2 == 0) goto b1"), "{out}");
        assert!(out.contains("return v2"), "{out}");
    }

    #[test]
    fn go_rendering_introduces_short_declarations() {
        let out = convert(TargetLanguage::Go);
        assert!(out.contains("func sub_401000()"), "{out}");
        assert!(out.contains("v0 := *v1;"), "{out}");
        assert!(out.contains("v2 := foo(v0);"), "{out}");
        assert!(out.contains("b1:"), "{out}");
    }

    #[test]
    fn ruby_rendering_wraps_function_in_end() {
        let out = convert(TargetLanguage::Ruby);
        assert!(out.contains("def sub_401000"), "{out}");
        assert!(out.contains("v0 = deref(v1)"), "{out}");
        assert!(out.trim_end().ends_with("end"), "{out}");
    }

    #[test]
    fn oversized_and_unbalanced_inputs_fail_typed() {
        let huge = "function sub_1() {\n".to_string()
            + &"  v0 = v1;\n".repeat(MAX_CONVERT_INPUT_BYTES / 8)
            + "}\n";
        assert!(convert_pseudocode(&huge, TargetLanguage::C).is_err());
        let unbalanced = "function sub_1() {\n  v0 = (v1;\n  return v0;\n}\n";
        assert!(convert_pseudocode(unbalanced, TargetLanguage::C).is_err());
        assert!(convert_pseudocode(unbalanced, TargetLanguage::Python).is_err());
    }

    #[test]
    fn deeply_nested_expression_converts_without_recursion() {
        let depth = 5000;
        let expr = format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
        let text = format!("function sub_1() {{\n  v0 = {expr};\n  return v0;\n}}\n");
        let out = convert_pseudocode(&text, TargetLanguage::Python).expect("conversion");
        assert!(out.contains("v0 = (((("), "{out}");
    }

    #[test]
    fn converter_throughput_smoke() {
        let mut text = String::from("function sub_401000() {\n");
        for i in 0..2000 {
            text.push_str(&format!("  v{i} = v{} + {i};\n", i + 1));
        }
        text.push_str("  return v0;\n}\n");
        let started = std::time::Instant::now();
        let out = convert_pseudocode(&text, TargetLanguage::Rust).expect("conversion");
        let elapsed = started.elapsed();
        println!("convert_ms={}", elapsed.as_millis());
        assert!(out.len() > 1000);
        assert!(elapsed.as_secs() < 10, "conversion too slow: {elapsed:?}");
    }

    #[test]
    fn converter_never_panics_on_random_bytes() {
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self) -> u64 {
                self.0 = self
                    .0
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                self.0 >> 33
            }
        }
        let alphabet: &[u8] = b"(){}[]\"'\\nabcxyz0123;=+*/#<>- \t";
        let mut rng = Lcg(0xC0FF_EE12_3456);
        for _ in 0..2000 {
            let len = (rng.next() % 300) as usize;
            let mut text = String::from("function sub_1() {\n");
            for _ in 0..len {
                text.push(alphabet[(rng.next() as usize) % alphabet.len()] as char);
            }
            text.push_str("\n}\n");
            for language in [
                TargetLanguage::C,
                TargetLanguage::Cpp,
                TargetLanguage::Rust,
                TargetLanguage::Python,
                TargetLanguage::Go,
                TargetLanguage::Ruby,
            ] {
                let _ = convert_pseudocode(&text, language);
            }
        }
    }

    #[test]
    fn unknown_lines_survive_as_comments_and_empty_input_errors() {
        let text = "function sub_1() {\n  mystery op;\n  return;\n}\n";
        let python = convert_pseudocode(text, TargetLanguage::Python).expect("conversion");
        assert!(python.contains("# unconverted: mystery op;"), "{python}");
        let c = convert_pseudocode(text, TargetLanguage::C).expect("conversion");
        assert!(c.contains("/* unconverted: mystery op; */") || c.contains("unconverted: mystery op;"), "{c}");
        assert!(convert_pseudocode("  \n", TargetLanguage::C).is_err());
    }
}
