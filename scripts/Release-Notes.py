"""Generate release notes from the tagged source's changelog and portable README."""
import argparse
from pathlib import Path
import re
import subprocess


def changelog_entry(changelog, version):
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected a stable semantic product version")
    headings = list(re.finditer(r"^## (.+)$", changelog, re.MULTILINE))
    matches = [index for index, heading in enumerate(headings)
               if re.fullmatch(rf"{re.escape(version)} - \d{{4}}-\d{{2}}-\d{{2}}", heading[1])]
    if len(matches) != 1:
        raise ValueError(f"Expected exactly one dated changelog entry for {version}")
    index = matches[0]
    start = headings[index].start()
    end = headings[index + 1].start() if index + 1 < len(headings) else len(changelog)
    return changelog[start:end].strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True)
    parser.add_argument("--source-commit", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if not re.fullmatch(r"[a-f0-9]{40}", args.source_commit):
        raise ValueError("Expected an exact source commit")
    documents = [
        subprocess.run(["git", "show", f"{args.source_commit}:{path}"], check=True,
                       capture_output=True, text=True, encoding="utf-8").stdout
        for path in [".github/CHANGELOG.md", "packaging/PORTABLE-README.txt"]
    ]
    notes = (changelog_entry(documents[0], args.version)
             + "\n\n---\n\n### Portable use\n\n```text\n" + documents[1].strip() + "\n```\n")
    args.output.write_text(notes, encoding="utf-8")


if __name__ == "__main__":
    main()
