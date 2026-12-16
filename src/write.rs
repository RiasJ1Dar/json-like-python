//! Writing JSON the way Python's `json.dumps` does.

use crate::Json;
use std::fmt::Write as _;

/// The options of Python's `json.dumps`, with Python's defaults.
///
/// `DumpOptions::default()` is `json.dumps(obj)`. Each method sets one
/// keyword argument:
///
/// ```
/// use json_like_python::{DumpOptions, Json};
///
/// let v = Json::parse(r#"{"b": "ї", "a": [1, 2]}"#).unwrap();
///
/// // json.dumps(v)
/// assert_eq!(v.dumps(&DumpOptions::default()), r#"{"b": "\u0457", "a": [1, 2]}"#);
///
/// // json.dumps(v, ensure_ascii=False, separators=(",", ":"))
/// let compact = DumpOptions::default().ensure_ascii(false).separators(",", ":");
/// assert_eq!(v.dumps(&compact), r#"{"b":"ї","a":[1,2]}"#);
///
/// // json.dumps(v, ensure_ascii=False, indent=2, sort_keys=True)
/// let pretty = DumpOptions::default().ensure_ascii(false).indent(2).sort_keys(true);
/// assert_eq!(v.dumps(&pretty), "{\n  \"a\": [\n    1,\n    2\n  ],\n  \"b\": \"ї\"\n}");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DumpOptions {
    indent: Option<String>,
    ensure_ascii: bool,
    sort_keys: bool,
    separators: Option<(String, String)>,
}

impl Default for DumpOptions {
    /// `json.dumps(obj)`: no indent, `ensure_ascii=True`, keys in order,
    /// default separators.
    fn default() -> Self {
        DumpOptions {
            indent: None,
            ensure_ascii: true,
            sort_keys: false,
            separators: None,
        }
    }
}

impl DumpOptions {
    /// `indent=n`: a new line per element, indented `n` spaces per level.
    /// `indent(0)` still breaks lines, as in Python.
    pub fn indent(mut self, spaces: usize) -> Self {
        self.indent = Some(" ".repeat(spaces));
        self
    }

    /// `indent="..."`: indent with this string per level, such as `"\t"`.
    pub fn indent_str(mut self, unit: impl Into<String>) -> Self {
        self.indent = Some(unit.into());
        self
    }

    /// `indent=None`: everything on one line. This is the default.
    pub fn no_indent(mut self) -> Self {
        self.indent = None;
        self
    }

    /// `ensure_ascii`: when `true` (the default), every non-ASCII character
    /// is written as `\uXXXX`, characters outside the BMP as a surrogate pair.
    pub fn ensure_ascii(mut self, on: bool) -> Self {
        self.ensure_ascii = on;
        self
    }

    /// `sort_keys`: write object keys in code point order.
    pub fn sort_keys(mut self, on: bool) -> Self {
        self.sort_keys = on;
        self
    }

    /// `separators=(item, key)`.
    ///
    /// When not set, Python uses `(", ", ": ")` without an indent and
    /// `(",", ": ")` with one, and so does this.
    pub fn separators(mut self, item: impl Into<String>, key: impl Into<String>) -> Self {
        self.separators = Some((item.into(), key.into()));
        self
    }

    fn resolved_separators(&self) -> (&str, &str) {
        match &self.separators {
            Some((item, key)) => (item, key),
            None if self.indent.is_some() => (",", ": "),
            None => (", ", ": "),
        }
    }
}

pub(crate) fn dumps(value: &Json, options: &DumpOptions) -> String {
    let mut out = String::new();
    let (item_sep, key_sep) = options.resolved_separators();
    let writer = Writer {
        options,
        item_sep,
        key_sep,
    };
    writer.value(value, &mut out, 0);
    out
}

struct Writer<'a> {
    options: &'a DumpOptions,
    item_sep: &'a str,
    key_sep: &'a str,
}

impl Writer<'_> {
    fn newline(&self, out: &mut String, level: usize) {
        if let Some(unit) = &self.options.indent {
            out.push('\n');
            for _ in 0..level {
                out.push_str(unit);
            }
        }
    }

    fn value(&self, value: &Json, out: &mut String, level: usize) {
        match value {
            Json::Null => out.push_str("null"),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::Number(n) => out.push_str(&n.python_text()),
            Json::String(s) => self.string(s, out),
            Json::Array(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(self.item_sep);
                    }
                    self.newline(out, level + 1);
                    self.value(item, out, level + 1);
                }
                self.newline(out, level);
                out.push(']');
            }
            Json::Object(members) => {
                if members.is_empty() {
                    out.push_str("{}");
                    return;
                }
                let mut order: Vec<&(String, Json)> = members.iter().collect();
                if self.options.sort_keys {
                    // String order is byte order of UTF-8, which is code point
                    // order — the order Python's sorted() gives str keys.
                    order.sort_by(|a, b| a.0.cmp(&b.0));
                }
                out.push('{');
                for (i, (key, item)) in order.into_iter().enumerate() {
                    if i > 0 {
                        out.push_str(self.item_sep);
                    }
                    self.newline(out, level + 1);
                    self.string(key, out);
                    out.push_str(self.key_sep);
                    self.value(item, out, level + 1);
                }
                self.newline(out, level);
                out.push('}');
            }
        }
    }

    fn string(&self, s: &str, out: &mut String) {
        out.push('"');
        for ch in s.chars() {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                c if (c as u32) < 0x20 => push_u_escape(out, c as u32),
                // With ensure_ascii, Python escapes everything outside
                // ' '..='~', which includes DEL (0x7f).
                c if self.options.ensure_ascii && !(' '..='~').contains(&c) => {
                    let mut units = [0u16; 2];
                    for unit in c.encode_utf16(&mut units) {
                        push_u_escape(out, u32::from(*unit));
                    }
                }
                c => out.push(c),
            }
        }
        out.push('"');
    }
}

fn push_u_escape(out: &mut String, unit: u32) {
    // Python writes the hex digits in lowercase.
    write!(out, "\\u{unit:04x}").expect("writing to a String cannot fail");
}
