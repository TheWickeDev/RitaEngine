"""Check owned source/function documentation coverage without third-party packages."""

from collections import Counter
from pathlib import Path
import ast
import json
import re
import sys

ROOT = Path(__file__).resolve().parents[1]


def functions(path, text):
    """Extract named function occurrences in supported owned source languages."""
    if path.suffix == ".py":
        return [node.name for node in ast.walk(ast.parse(text))
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))]
    if path.suffix in {".rs", ".wgsl"}:
        declaration = r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:(?:async|const)\s+)?(?:@\w+\s+)?fn\s+(\w+)\s*[(<]"
        return re.findall(declaration, text, re.M)
    if path.suffix == ".ps1":
        return re.findall(r"^\s*function\s+([\w-]+)", text, re.M | re.I)
    return []


def check():
    """Compare all source files and function counts against explanatory Markdown tables."""
    manifest = json.loads((ROOT / "docs/code/coverage.json").read_text(encoding="utf-8"))
    source_suffixes = {".rs", ".wgsl", ".ps1", ".py", ".cmd"}
    sources = {p.relative_to(ROOT).as_posix() for base in
               ["tools", "scripts", "crates", "apps", "examples", "tests", "benches"]
               for p in (ROOT / base).rglob("*")
               if p.suffix in source_suffixes and "target" not in p.parts}
    sources.update(p.name for p in ROOT.iterdir() if p.is_file() and p.suffix in source_suffixes)
    sources.update(p.relative_to(ROOT).as_posix() for p in (ROOT / ".github/workflows").glob("*.yml"))
    errors = []
    total = 0
    for missing in sorted(sources - manifest.keys()):
        errors.append(f"Source has no documentation mapping: {missing}")
    for source, document in manifest.items():
        path = ROOT / source
        doc = ROOT / "docs/code" / document
        if not path.is_file() or not doc.is_file():
            errors.append(f"Missing source/document: {source} -> {document}")
            continue
        text = path.read_text(encoding="utf-8-sig")
        explanation = doc.read_text(encoding="utf-8")
        declared = Counter(functions(path, text))
        documented = Counter(re.findall(r"^\| `([^`]+)` \|", explanation, re.M))
        total += sum(declared.values())
        for name, count in declared.items():
            if documented[name] != count:
                errors.append(f"Function coverage: {source}::{name}: source={count}, docs={documented[name]}")
        for name in documented.keys() - declared.keys():
            errors.append(f"Stale function documentation: {document}::{name}")
        for line in explanation.splitlines():
            if re.match(r"^\| `[^`]+` \|", line) and len(line.split("|")) < 8:
                errors.append(f"Incomplete function contract: {document}: {line}")
        if len(explanation) < 180:
            errors.append(f"Description too short: {document}")
    for extra in manifest.keys() - sources:
        errors.append(f"Stale source mapping: {extra}")
    if errors:
        print("\n".join(errors))
        return 1
    print(f"PASS documentation: {len(sources)} source/workflow files, {total} named functions.")
    return 0


if __name__ == "__main__":
    sys.exit(check())
