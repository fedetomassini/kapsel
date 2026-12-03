"""Publish an approved draft only after verifying its remote assets against the reviewed bytes."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile


def run(*command):
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    return result.stdout


def publish(directory, approval, version, source_commit, repository, notes):
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected a stable semantic product version")
    if not re.fullmatch(r"[a-f0-9]{40}", source_commit):
        raise ValueError("Expected an exact source commit")
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repository):
        raise ValueError("Expected owner/repository")
    # Keep the approval gate on this entry point too, not just in the calling workflow.
    run(sys.executable, str(Path(__file__).with_name("Verify-PortableRelease.py")),
        "--directory", str(directory), "--approval", str(approval),
        "--version", version, "--source-commit", source_commit)
    archives = list(directory.glob("*.zip"))
    if len(archives) != 1:
        raise ValueError("Expected exactly one approved ZIP")
    archive = archives[0]
    expected = {
        archive.name: archive,
        archive.name + ".sha256": archive.with_suffix(".zip.sha256"),
        "RELEASE-APPROVAL.json": approval,
    }
    tag = f"v{version}"
    release = json.loads(run("gh", "release", "view", tag, "--repo", repository,
                             "--json", "databaseId,isDraft,tagName,targetCommitish,assets,body"))
    if (release["isDraft"] is not True or release["tagName"] != tag
            or release["targetCommitish"] != source_commit):
        raise ValueError("Expected an unpublished draft targeting the exact approved source")
    if release["body"].replace("\r\n", "\n").strip() != notes.read_text(encoding="utf-8").strip():
        raise ValueError("Draft notes differ from the candidate's versioned changelog and instructions")
    assets = release["assets"]
    if len(assets) != len(expected) or {asset["name"] for asset in assets} != set(expected):
        raise ValueError("Draft assets differ from the approved release file set")
    if any(asset["state"] != "uploaded" for asset in assets):
        raise ValueError("Draft contains an incomplete upload")
    # A draft may not have created its tag yet. Existing lightweight/annotated tags must agree.
    refs = run("git", "ls-remote", "origin", f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}")
    targets = dict(line.split()[::-1] for line in refs.splitlines())
    target = targets.get(f"refs/tags/{tag}^{{}}", targets.get(f"refs/tags/{tag}"))
    if target is not None and target != source_commit:
        raise ValueError("Existing release tag points to different source")
    with tempfile.TemporaryDirectory(prefix="kapsel-publish-") as temporary:
        command = ["gh", "release", "download", tag, "--repo", repository, "--dir", temporary]
        for name in expected:
            command.extend(["--pattern", name])
        run(*command)
        downloaded = Path(temporary)
        if {file.name for file in downloaded.iterdir()} != set(expected):
            raise ValueError("Downloaded release file set is incomplete")
        for name, local in expected.items():
            if hashlib.sha256((downloaded / name).read_bytes()).digest() != hashlib.sha256(local.read_bytes()).digest():
                raise ValueError(f"Remote release asset differs from reviewed bytes: {name}")
    release_id = release["databaseId"]
    if type(release_id) is not int or release_id <= 0:
        raise ValueError("Invalid release ID")
    # Address the checked release ID, not a potentially replaced tag lookup. Never replace assets.
    published = json.loads(run("gh", "api", "--method", "PATCH",
                               f"repos/{repository}/releases/{release_id}", "-F", "draft=false"))
    if published.get("draft") is not False or published.get("tag_name") != tag:
        raise ValueError("GitHub did not confirm release publication; inspect before retrying")
    print(f"RELEASE_PUBLISHED: {published['html_url']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--approval", type=Path, required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--source-commit", required=True)
    parser.add_argument("--repository", required=True)
    parser.add_argument("--notes", type=Path, required=True)
    args = parser.parse_args()
    publish(args.directory, args.approval, args.version, args.source_commit, args.repository, args.notes)


if __name__ == "__main__":
    main()
