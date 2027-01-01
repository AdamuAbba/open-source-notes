#!/usr/bin/env python3
"""Check that every relative link in the Markdown files points to a real file.

Run it from anywhere in the repo: python3 .github/scripts/check_links.py
"""

import os
import re
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote

FENCE = re.compile(r"^\s*(`{3,}|~{3,})")
LINK = re.compile(r"\]\(([^)\s]+)[^)]*\)")
SCHEME = re.compile(r"[a-z][a-z0-9+.-]*:", re.IGNORECASE)


def broken_links(root, path):
    fence = None
    for number, line in enumerate((root / path).read_text().splitlines(), 1):
        text = line.strip()
        marker = FENCE.match(line)
        if fence:
            # Skip code blocks, up to the fence that closes them
            if marker and text.startswith(fence) and not text.strip(fence[0]):
                fence = None
        elif marker:
            fence = marker.group(1)
        else:
            for target in LINK.findall(re.sub(r"`[^`]*`", "code", line)):
                file = unquote(target.split("#")[0])
                if file and not SCHEME.match(file) and not (root / path.parent / file).exists():
                    yield number, target


def main():
    git = ["git", "rev-parse", "--show-toplevel"]
    root = Path(subprocess.check_output(git, text=True).strip())
    listing = ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "*.md"]
    names = subprocess.check_output(listing, cwd=root, text=True).split("\0")
    paths = sorted({Path(name) for name in names if name and (root / name).exists()})

    broken = 0
    for path in paths:
        for number, target in broken_links(root, path):
            broken += 1
            print(f"{path}:{number}: broken link: {target}")
            if os.environ.get("GITHUB_ACTIONS"):
                print(f"::error file={path},line={number}::broken link: {target}")
    print(f"Checked {len(paths)} files, {broken} broken links")
    return 1 if broken else 0


if __name__ == "__main__":
    sys.exit(main())
