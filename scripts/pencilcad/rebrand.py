#!/usr/bin/env python3
"""Show the PencilCAD name and links wherever a user sees SolidCraft's.

PencilCAD is a fork of SolidCraft, whose name, logo and app icon may not be used by a modified
build given to other people (LICENSE-BRAND). Run this after merging SolidCraft's changes, so that
the new texts carry PencilCAD's name too; running it twice changes nothing.

    python3 scripts/pencilcad/rebrand.py           rewrite the files
    python3 scripts/pencilcad/rebrand.py --check   only list what would change (exit code 1)

It changes the app's texts (message catalogs, Rust string literals, the descriptions of command
parameters), the agent skills, the user guide and the names the operating system shows. It leaves
alone what is not shown or must stay: crate, module, environment variable and file format names,
folder paths, code comments, the copyright and licence notices, and links to SolidCraft's own
issues and pull requests. The pictures and clips in docs/ show PencilCAD's title bar; a new one
from SolidCraft needs taking again (examples/demo/doc_shots.py).
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FORK = "https://github.com/frinaldi69/PencilCAD"

# SolidCraft in a path, an identifier or a credit is not the product's displayed name.
NAME = re.compile(
    r"""(?:(?<![/\\\w])|(?<=\\n))(?<!id=")(?<!\w\.)(?<!based\ on\ )(?<!modified\ version\ of\ )SolidCraft(?!
        \.(?:app|AppImage|exe|EXE|sym|icns|icon)\b   # files of the desktop packages
      | [\\/](?!\s)(?!")(?=[A-Za-z]*[\\/.])          # a folder in a path
      | [A-Z_]\w*                                    # an identifier
      | \ contributors | \ maintainers               # credits
      | \ Brand\ Licen[cs]e
      | \ Test\b                                    # the signer of a signed test design
      | \ Drawing\ Symbols                           # a font family's name, saved in designs
      | \ --cli\b                                    # the macOS app's executable
    )""",
    re.VERBOSE,
)

# Comments, raw strings, strings, characters and lifetimes of Rust, in that order.
RUST = re.compile(
    r"""//[^\n]*|/\*.*?\*/|\b(?:b|c)?r(\#*)".*?"\1|(?:\b(?:b|c))?"(?:\\.|[^"\\])*"|'(?:\\.[^']*|[^'\\])'|'[a-zA-Z_]\w*""",
    re.DOTALL | re.VERBOSE,
)

# Rust files whose SolidCraft literals are folder names, file format keys or credits, not texts.
RUST_KEEP = {
    "crates/engine/src/crash_symbols.rs",
    "crates/engine/src/recovery.rs",
    "crates/io/src/export_stamp.rs",
    "crates/engine/src/plugin/user_storage.rs",
    "crates/doc/src/appearance_pack.rs",
}
# Documents that tell SolidCraft's own history, or that a command writes.
TEXT_KEEP = {"docs/kernel-cases.md", "docs/compatibility.md", "docs/features.md", "examples/studio/textures/ATTRIBUTION.md"}
# Single literals to keep, by the code just before them: folder, keychain and file names.
RUST_KEEP_AFTER = re.compile(r"""(?:storage_dir\(|Keychain\(|_WRAPPER_MARKER: &str =|SOLIDCRAFT_SYSTEM: &str =|const APP: &str = if cfg!\(target_os = "macos"\) \{)\s*$""")

# A problem report on SolidCraft's private ticket server, named in a comment.
TICKET = re.compile(r"\[(T-\d+)\]\(https://tickets\.solidcraft\.io/t/\d+\)")

# SolidCraft's own online services. PencilCAD has none of these, and must never send its users'
# reports or statistics to SolidCraft's: `.invalid` never resolves (RFC 2606).
SERVICES = re.compile(r"\b(tickets|metrics|workshop)\.solidcraft\.io\b", re.ASCII)

GUIDE = re.compile(r"https://docs\.solidcraft\.io/((?:guide|reference|dev)/[\w-]+)\.html")
LINKS = [
    (TICKET, r"\1"),
    (SERVICES, r"\1.pencilcad.invalid"),
    (GUIDE, FORK + r"/blob/main/docs/book/src/\1.md"),
    (re.compile(r"https://docs\.solidcraft\.io/?(?=[\s)\"'>\]]|$)", re.M), FORK + "/tree/main/docs/book/src"),
    (re.compile(r"https://github\.com/(?:tangency-labs|bherbruck)/solidcraft(?=/(?:blob|tree|edit|releases|security)\b|/issues(?!/\d)|[\s)\"'>#\]]|$)", re.M), FORK),
    (re.compile(r"https://api\.github\.com/repos/tangency-labs/solidcraft(?=/)"), "https://api.github.com/repos/frinaldi69/PencilCAD"),
    (re.compile(r"(?:(?<=-R )|(?<=--repo )|(?<=repo fork ))tangency-labs/solidcraft\b"), "frinaldi69/PencilCAD"),
    (re.compile(r"https://github\.com/(?:tangency-labs|bherbruck)/solidcraft\.git\b"), FORK + ".git"),
]
# In prose only: the Rust tests use solidcraft.io as an example address.
PROSE_LINKS = [
    (re.compile(r"https://(?:docs\.)?solidcraft\.io(?:/(?:app|download))?/?(?=[\s)\"'>\]]|$)", re.M), FORK),
]

TEXT = [
    "assets/locales/*.json",
    "assets/locales/pending/*.json",
    "crates/ui-text/locales/*.json",
    "crates/look/themes/*.json",
    "assets/platforms/linux/*.desktop",
    "assets/platforms/linux/*.xml",
    "assets/platforms/linux/*.xml.in",
    "assets/platforms/windows/*.wxl",
    "packaging/windows/policies/*.adml",
    "skills/*.md",
    ".agents/skills/*.md",
    "AGENTS.md",
    "docs/book/src/*.md",
    "docs/book/book.toml",
    "docs/*.md",
    "CONTRIBUTING.md",
    "DISCLAIMER.md",
    ".github/release-notes.md",
    "SECURITY.md",
    "python/README.md",
    "python/pyproject.toml",
    "examples/studio/*.md",
    ".github/ISSUE_TEMPLATE/*.yml",
]
CODE = ["crates/*.rs", "apps/*.rs"]
PYTHON = ["python/src/*.py"]
# The name in the Python package's messages and docs, not a folder of an installed app.
PYTHON_NAME = re.compile(r"""(?<!["/\\\w])SolidCraft(?!\w|"|\.app\b| --cli\b)""")
# Only the links of these: the name in them is a package's or a comment's.
LINKED = ["flake.nix", "typescript/package.json", "packaging/windows/check-msi-scopes.ps1"]


def files(patterns):
    out = subprocess.check_output(["git", "ls-files", "-z", "--", *patterns], cwd=ROOT)
    return [f for f in out.decode().split("\0") if f]


def linked(text):
    for old, new in LINKS:
        text = old.sub(new, text)
    return text


def shown(text):
    return linked(NAME.sub("PencilCAD", text))


def prose(text):
    text = shown(text)
    for old, new in PROSE_LINKS:
        text = old.sub(new, text)
    return text


def python(text):
    return linked(PYTHON_NAME.sub("PencilCAD", text))


def rust(text):
    # The comments of a command's parameters and results are their descriptions: MCP and the
    # command reference show them.
    described = "JsonSchema" in text

    def one(m):
        s = m.group(0)
        if s.startswith("///") and described:
            return shown(s)
        if s.startswith(("//", "/*")):
            return SERVICES.sub(r"\1.pencilcad.invalid", TICKET.sub(r"\1", s))
        if s.startswith("'") or RUST_KEEP_AFTER.search(text[max(0, m.start() - 80) : m.start()]):
            return s
        return shown(s)

    return RUST.sub(one, text)


def main():
    check = "--check" in sys.argv[1:]
    changed = []
    for patterns, rewrite in ((TEXT, prose), (CODE, rust), (PYTHON, python), (LINKED, linked)):
        for name in files(patterns):
            path = ROOT / name
            if name in RUST_KEEP | TEXT_KEEP or not path.is_file():
                continue
            old = path.read_bytes().decode()
            new = rewrite(old)
            if new != old:
                changed.append(name)
                if not check:
                    path.write_bytes(new.encode())
    for name in changed:
        print(name)
    print(f"{len(changed)} files {'would change' if check else 'changed'}", file=sys.stderr)
    return 1 if check and changed else 0


if __name__ == "__main__":
    sys.exit(main())
