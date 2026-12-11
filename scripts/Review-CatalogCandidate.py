"""Read-only candidate metadata evidence. Never downloads or executes an installer."""
import base64
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
LIMIT = 1024 * 1024


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise ValueError("Redirects are not allowed for provider metadata.")


def fetch(url):
    parsed = urllib.parse.urlsplit(url)
    if parsed.scheme != "https" or parsed.netloc not in {"api.github.com", "community.chocolatey.org"}:
        raise ValueError("Unsupported metadata origin.")
    headers = {"User-Agent": "Kapsel-Catalog-Review",
               "Accept": "application/vnd.github+json" if parsed.netloc == "api.github.com"
               else "application/atom+xml"}
    if parsed.netloc == "api.github.com" and os.environ.get("GH_TOKEN"):
        headers["Authorization"] = f"Bearer {os.environ['GH_TOKEN']}"
    request = urllib.request.Request(url, headers=headers)
    with urllib.request.build_opener(NoRedirect()).open(request, timeout=20) as response:
        data = response.read(LIMIT + 1)
    if len(data) > LIMIT:
        raise ValueError("Provider metadata exceeds the size limit.")
    return data


def validate_inputs(discussion, winget, winget_version, choco, choco_version):
    if not re.fullmatch(r"[1-9][0-9]{0,9}", discussion):
        raise ValueError("Expected a positive discussion number.")
    if winget == choco == "na":
        raise ValueError("At least one published provider package is required.")
    for provider, identifier, version in [
        ("WinGet", winget, winget_version), ("Chocolatey", choco, choco_version)
    ]:
        if identifier == "na":
            if version:
                raise ValueError(f"{provider}: unavailable packages cannot have a version.")
            continue
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._+-]{0,127}", identifier):
            raise ValueError(f"{provider}: invalid package identifier.")
        if provider == "WinGet" and any(not part for part in identifier.split(".")):
            raise ValueError("WinGet: empty identifier component.")
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._+-]{0,79}", version):
            raise ValueError(f"{provider}: an exact published version is required.")


def review(discussion, winget, winget_version, choco, choco_version, catalog, request=fetch):
    validate_inputs(discussion, winget, winget_version, choco, choco_version)
    duplicates = [
        key for key, entry in catalog.items()
        if (winget != "na" and entry["winget"].casefold() == winget.casefold())
        or (choco != "na" and entry["choco"].casefold() == choco.casefold())
    ]
    if duplicates:
        raise ValueError(f"Provider identifier already in catalog: {', '.join(duplicates)}")
    evidence = {}
    if winget != "na":
        api = "https://api.github.com/repos/microsoft/winget-pkgs"
        commit = json.loads(request(f"{api}/commits/master"))["sha"]
        if not re.fullmatch(r"[a-f0-9]{40}", commit):
            raise ValueError("Invalid upstream WinGet revision.")
        path = f"manifests/{winget[0].lower()}/{'/'.join(winget.split('.'))}/{winget_version}"
        files = []
        for suffix in [".yaml", ".installer.yaml"]:
            name = f"{winget}{suffix}"
            url = f"{api}/contents/{urllib.parse.quote(path + '/' + name, safe='/')}?ref={commit}"
            try:
                item = json.loads(request(url))
            except urllib.error.HTTPError as error:
                error.close()
                if suffix == ".installer.yaml" and error.code == 404:
                    continue  # Singleton manifests have no separate installer document.
                raise
            if item.get("type") != "file" or item.get("encoding") != "base64":
                raise ValueError("Expected a regular WinGet manifest document.")
            raw = base64.b64decode("".join(item["content"].split()), validate=True)
            if len(raw) > LIMIT:
                raise ValueError("WinGet manifest exceeds the size limit.")
            files.append({"file": name, "sha256": hashlib.sha256(raw).hexdigest(),
                          "text": raw.decode("utf-8-sig")})
        evidence["winget"] = {
            "id": winget, "version": winget_version, "revision": commit,
            "source": f"https://github.com/microsoft/winget-pkgs/tree/{commit}/{path}",
            "manifests": files,
        }
    if choco != "na":
        url = f"https://community.chocolatey.org/api/v2/Packages(Id='{urllib.parse.quote(choco, safe='')}',Version='{urllib.parse.quote(choco_version, safe='')}')"
        raw = request(url)
        # No DTD/entities are needed in the public feed. Reject them before XML parsing.
        text = raw.decode("utf-8-sig")
        if "\0" in text:
            raise ValueError("Expected UTF-8 XML metadata without NUL bytes.")
        if re.search(r"<!\s*(DOCTYPE|ENTITY)", text, re.IGNORECASE):
            raise ValueError("DTD/entities are not allowed in package metadata.")
        root = ET.fromstring(text)
        ns = {"a": "http://www.w3.org/2005/Atom",
              "m": "http://schemas.microsoft.com/ado/2007/08/dataservices/metadata",
              "d": "http://schemas.microsoft.com/ado/2007/08/dataservices"}
        props = root.find("m:properties", ns)
        if props is None or root.findtext("a:title", namespaces=ns) != choco:
            raise ValueError("Chocolatey package identity mismatch.")
        values = {element.tag.split("}")[-1]: element.text for element in props}
        if (values.get("Version") != choco_version or values.get("IsApproved") != "true"
                or values.get("PackageStatus") != "Approved"):
            raise ValueError("The exact Chocolatey version is not approved.")
        evidence["chocolatey"] = {"id": choco, "version": choco_version, "source": url,
                                 "metadata_sha256": hashlib.sha256(raw).hexdigest(), "metadata": values}
    return {
        "discussion": f"https://github.com/fedetomassini/kapsel/discussions/{discussion}",
        "checked_at": datetime.now(timezone.utc).isoformat(),
        "status": "metadata_collected_manual_review_required", "evidence": evidence,
        "not_verified": [
            "Independent adoption, publisher identity, licensing and privacy require human review.",
            "WinGet documents are retained as source evidence, not semantically validated as installers.",
            "Installer downloads/hashes, Authenticode, antivirus and install/uninstall were NOT checked.",
            "Provider metadata and scan statuses are not a guarantee of software safety.",
            "Inputs are the maintainer-selected IDs/versions, not an approval of mutable discussion text.",
        ],
    }


def main():
    output = Path(os.environ.get("CATALOG_REVIEW_OUTPUT", "catalog-review.json"))
    try:
        catalog = json.loads((ROOT / "src/applications.json").read_text(encoding="utf-8-sig"))
        report = review(*(os.environ.get(name, "").strip() for name in [
            "CANDIDATE_DISCUSSION", "CANDIDATE_WINGET", "CANDIDATE_WINGET_VERSION",
            "CANDIDATE_CHOCO", "CANDIDATE_CHOCO_VERSION",
        ]), catalog)
    except (ValueError, KeyError, OSError, ET.ParseError) as error:
        output.write_text(json.dumps({"status": "failed", "error": str(error)}, indent=2), encoding="utf-8")
        raise SystemExit("Candidate metadata review failed; inspect the JSON report.") from None
    output.write_text(json.dumps(report, ensure_ascii=True, indent=2), encoding="utf-8")
    print("Metadata evidence collected. Manual review required; no application was added.")


if __name__ == "__main__":
    main()
