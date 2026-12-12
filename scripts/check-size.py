#!/usr/bin/env python3
"""单源文件 ≤600 行(AGENTS.md §3)。超限列出文件名与行数;跳过 vendor/。

用法:python scripts/check-size.py [上限,默认 600]
"""

from __future__ import annotations

import sys
from pathlib import Path

LIMIT_DEFAULT = 600
SKIP_DIRS = {"target", "dist", ".git", "vendor", "node_modules", "tmp", "local"}


def check(limit: int) -> int:
    root = Path(__file__).resolve().parent.parent
    offenders: list[tuple[Path, int]] = []
    for path in root.rglob("*.rs"):
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        lines = path.read_text(encoding="utf-8").count("\n") + 1
        if lines > limit:
            offenders.append((path.relative_to(root), lines))
    if offenders:
        for path, lines in sorted(offenders, key=lambda item: -item[1]):
            print(f"OVER LIMIT {lines:>5} lines: {path}")
        return 1
    print(f"ok: all .rs files within {limit} lines")
    return 0


def main() -> int:
    limit = int(sys.argv[1]) if len(sys.argv) > 1 else LIMIT_DEFAULT
    return check(limit)


if __name__ == "__main__":
    sys.exit(main())
