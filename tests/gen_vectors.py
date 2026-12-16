"""Regenerate tests/vectors.txt from CPython's own json module.

The Rust test reads this file; it never runs Python. Re-run after adding
cases:  python tests/gen_vectors.py

Format, all UTF-8, every payload length-prefixed so any bytes are safe:
    case <name>
    input <n>\n<n bytes>\n
    opts indent=<-|N|tab> ascii=<0|1> sort=<0|1> sep=<default|compact>
    expect <n>\n<n bytes>\n
    ...
    error <name>
    input <n>\n<n bytes>\n
"""
import json
import pathlib
import sys

CASES = {
    "numbers": r'{"z": 1, "a": [1, 2.5, -0, -0.0, 1e20, 1E5, 0.1, 1e-7, 1.0, 123.0, 1.50]}',
    "big_integers": r'[123456789012345678901234567890, -98765432109876543210, 12345678901234567890.5]',
    "float_edges": r'[1.7976931348623157e308, 5e-324, 0.30000000000000004, 1e16, 1e15, 9007199254740993.0, 1e400, -1e400, 0.0001, 0.00001]',
    "strings": r'["Привіт, світ", "😀 emoji", "tab\there", "nl\nx", "quote\" back\\ slash/", "\u0001\u001f\u007f", "  ", "é ", "\/escaped slash", "\b\f\r"]',
    "duplicate_keys": r'{"a": 1, "b": 2, "a": 3}',
    "empty_nesting": r'{"a": {}, "b": [], "c": [[]], "d": [{}], "e": {"f": {"g": []}}}',
    "key_order": r'{"b": 1, "a": 2, "Я": 3, "A": 4, "é": 5, "😀": 6, "": 7, "a\u0000": 8}',
    "scalar_string": r'"just a string"',
    "scalar_number": r'42',
    "scalar_true": r'true',
    "scalar_null": r'null',
    "scalar_negative_zero": r'-0',
    "whitespace": '  {\r\n\t"x" :\t[ 1 , 2 ] ,"y":{ } }  ',
    "deep": "[" * 100 + "1" + "]" * 100,
}

ERRORS = {
    "missing_value": r'{"a":}',
    "unclosed_array": r'[1,2',
    "unclosed_string": r'"abc',
    "leading_zero": r'01',
    "trailing_comma_array": r'[1,]',
    "trailing_comma_object": r'{"a":1,}',
    "bare_fraction": r'[.5]',
    "dot_without_digits": r'[1.]',
    "exponent_without_digits": r'[1e]',
    "bad_escape": r'"\x"',
    "single_quotes": r"'single'",
    "short_unicode_escape": r'"\u12"',
    "non_string_key": r'{1:2}',
    "missing_comma": r'[1 2]',
    "truncated_literal": r'tru',
    "raw_control_character": '"a\u0001b"',
    "empty": '',
    "only_whitespace": '   ',
    "trailing_data": r'{} {}',
    "plus_sign": r'+1',
}

OPTSETS = [
    # (indent, ensure_ascii, sort_keys, separators)
    (None, True, False, "default"),     # json.dumps(obj)
    (None, False, False, "default"),
    (None, False, False, "compact"),    # separators=(",", ":")
    (None, True, True, "compact"),
    (0, False, False, "default"),
    (1, False, False, "default"),
    (2, True, True, "default"),
    (4, False, True, "default"),
    ("\t", False, False, "default"),
]


def dumps(value, indent, ascii_, sort, sep):
    kwargs = {"ensure_ascii": ascii_, "sort_keys": sort}
    if indent is not None:
        kwargs["indent"] = indent
    if sep == "compact":
        kwargs["separators"] = (",", ":")
    return json.dumps(value, **kwargs)


def block(tag, payload):
    data = payload.encode("utf-8")
    return f"{tag} {len(data)}\n".encode() + data + b"\n"


def main():
    out = bytearray()
    for name, text in CASES.items():
        value = json.loads(text)
        out += f"case {name}\n".encode()
        out += block("input", text)
        for indent, ascii_, sort, sep in OPTSETS:
            ind = "-" if indent is None else ("tab" if indent == "\t" else str(indent))
            out += f"opts indent={ind} ascii={int(ascii_)} sort={int(sort)} sep={sep}\n".encode()
            out += block("expect", dumps(value, indent, ascii_, sort, sep))
    for name, text in ERRORS.items():
        try:
            json.loads(text)
        except ValueError:
            pass
        else:
            sys.exit(f"CPython accepted error case {name!r}; drop it or fix it")
        out += f"error {name}\n".encode()
        out += block("input", text)
    path = pathlib.Path(__file__).with_name("vectors.txt")
    path.write_bytes(bytes(out))
    print(f"wrote {path} ({len(out)} bytes) with CPython {sys.version.split()[0]}")


if __name__ == "__main__":
    main()
