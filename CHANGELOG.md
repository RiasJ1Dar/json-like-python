# Changelog

## 0.1.0 — unreleased

First release. Extracted from [modhub](https://github.com/RiasJ1Dar/modhub)
and reworked for publication:

- output checked byte for byte against CPython vectors for indent,
  ensure_ascii, sort_keys and separators
- `Number` can only hold valid JSON number text
- structured `ParseError` with kind, line, column and offset
- duplicate keys in large objects are found through a hash map while
  parsing, so a hostile object cannot make parsing quadratic
