#!/usr/bin/env python3
"""Write data/operator-dictionary.json from the two upstream tables.

The WPT copy has the spacing and the properties per (content, form). The MathML Core table is the only
source for `fence` and `separator`, so this script merges them into one file and the build parses once.

Run from anywhere: python3 data/update-operator-dictionary.py
"""

import html
import json
import pathlib
import re
import urllib.request

SOURCES = {
    "dictionary": "https://raw.githubusercontent.com/web-platform-tests/wpt/master/"
    "mathml/support/operator-dictionary.json",
    "properties": "https://raw.githubusercontent.com/w3c/mathml-core/main/"
    "tables/operator-dictionary.html",
}
OUT = pathlib.Path(__file__).resolve().parent / "operator-dictionary.json"


def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as response:
        return response.read().decode("utf-8")


def flags(table):
    """The `fence` and `separator` flags of each (content, form), from the Core table."""
    found = {}
    for row in table.split("<tr>")[1:]:
        cells = [html.unescape(re.sub(r"<[^>]+>", "", cell.split("</td>")[0]))
                 for cell in row.split("<td>")[1:] if "</td>" in cell]
        if len(cells) < 6:
            continue
        text, _, form, _, _, properties = cells[:6]
        text = text.split(" U+")[0]
        words = properties.split()
        found[f"{text} {form}"] = {
            "fence": "fence" in words,
            "separator": "separator" in words,
        }
    return found


def main():
    dictionary = json.loads(fetch(SOURCES["dictionary"]))["dictionary"]
    core = flags(fetch(SOURCES["properties"]))

    merged = {}
    for key, entry in dictionary.items():
        entry = dict(entry)
        for name, present in core.get(key, {}).items():
            if present:
                entry[name] = True
        merged[key] = entry

    # U+223F is an infix operator in the MathML3 table but missing from the WPT JSON.
    merged.setdefault("∿ infix", {"lspace": 3, "rspace": 3})
    OUT.write_text(json.dumps({"dictionary": merged}, indent=2, sort_keys=True,
                              ensure_ascii=False) + "\n")
    fences = sum(1 for entry in merged.values() if entry.get("fence"))
    separators = sum(1 for entry in merged.values() if entry.get("separator"))
    print(f"{len(merged)} entries, {fences} fence, {separators} separator, written to {OUT}")


if __name__ == "__main__":
    main()
