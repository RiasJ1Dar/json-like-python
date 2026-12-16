# json-like-python

[![crates.io](https://img.shields.io/crates/v/json-like-python.svg)](https://crates.io/crates/json-like-python)
[![docs.rs](https://docs.rs/json-like-python/badge.svg)](https://docs.rs/json-like-python)

JSON that reads and writes **byte for byte** like Python's `json` module.
No dependencies.

```toml
[dependencies]
json-like-python = "0.1"
```

```rust
use json_like_python::{DumpOptions, Json};

let mut config = Json::parse(r#"{"name": "modhub", "version": 1e20, "tags": []}"#)?;
config.set("updated", "2026-12-16");   // new key goes to the end, like a dict
config.set("name", "modhub 2");        // existing key keeps its place

// json.dumps(config, ensure_ascii=False, indent=2)
let text = config.dumps(&DumpOptions::default().ensure_ascii(false).indent(2));
assert_eq!(text, r#"{
  "name": "modhub 2",
  "version": 1e+20,
  "tags": [],
  "updated": "2026-12-16"
}"#);
```

## Why

When a Rust tool and a Python script edit the same JSON file, every
difference in *how* they write it becomes noise in `git diff`: key order,
`1e+20` vs `1e20`, `ї` vs `ї`, `": "` vs `":"`. This crate writes exactly
what CPython's `json.dumps` writes, so the file only changes where the data
changed.

## Options

`DumpOptions::default()` is `json.dumps(obj)`. Each method is one keyword
argument:

| Python | Here |
|---|---|
| `indent=2` | `.indent(2)` |
| `indent="\t"` | `.indent_str("\t")` |
| `ensure_ascii=False` | `.ensure_ascii(false)` |
| `sort_keys=True` | `.sort_keys(true)` |
| `separators=(",", ":")` | `.separators(",", ":")` |

`Display` on a `Json` value gives `json.dumps(value)` with the defaults.

## How it is checked

`tests/gen_vectors.py` runs CPython's own `json.loads` and `json.dumps` and
writes the results to `tests/vectors.txt`; the Rust test compares against
that file byte for byte (it never runs Python). Currently 14 inputs × 9
option sets — numbers at the edges of `f64`, 30-digit integers, emoji,
control characters, U+2028, duplicate keys, empty nesting, sort order of
non-ASCII keys, 100 levels of nesting — plus 20 inputs CPython refuses,
which must be refused here too.

## How values map

| JSON | Python after `json.loads` | Here |
|---|---|---|
| object | `dict`, insertion order | `Json::Object`, pairs in file order |
| repeated key | last value wins, first position kept | the same |
| integer | `int`, any size | `Number`, text kept exactly |
| fraction or exponent | `float` | `Number`, written via `f64` as Python's `repr` |

Integers of any length round-trip exactly. Floats round-trip as Python's do:
`12345678901234567890.5` becomes `1.2345678901234567e+19` in both.

## Where it differs from CPython, on purpose

* **BOM** — CPython refuses a leading byte-order mark; this skips it,
  because Windows tools write one.
* **`NaN`, `Infinity`** — CPython accepts them as input; this follows
  RFC 8259 and refuses them. Output can still contain `Infinity` for an
  overflowing number like `1e400`, as CPython's does.
* **Lone surrogates** — `"\ud800"` with no low half becomes U+FFFD; a Rust
  string cannot hold it.
* **Depth** — nesting stops at 512 levels instead of a `RecursionError`.

## Not the right tool when

* You want typed structs — use [`serde_json`](https://crates.io/crates/serde_json).
* Your objects have thousands of keys and you look keys up often — an object
  is a `Vec` of pairs, so `get` and `set` are linear. Parsing stays linear
  either way: duplicate detection switches to a hash map for large objects.

## Origin

Extracted from [modhub](https://github.com/RiasJ1Dar/modhub), a Rust tool
that edits JSON registries also maintained by Python scripts.

## License

MIT OR Apache-2.0, at your option.
