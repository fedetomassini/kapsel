"""Offline tests only: metadata fixtures never install or download software."""
import base64
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch, MagicMock
import urllib.error

spec = importlib.util.spec_from_file_location(
    "catalog_review", Path(__file__).resolve().parents[2] / "scripts/Review-CatalogCandidate.py")
reviewer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reviewer)


def package_xml(**overrides):
    properties = {"Version": "1.2.3", "IsApproved": "true", "PackageStatus": "Approved",
                  "PackageScanStatus": "Flagged", **overrides}
    return (
        '<entry xmlns="http://www.w3.org/2005/Atom" '
        'xmlns:m="http://schemas.microsoft.com/ado/2007/08/dataservices/metadata" '
        'xmlns:d="http://schemas.microsoft.com/ado/2007/08/dataservices">'
        '<title type="text">example-app</title><m:properties>'
        + "".join(f"<d:{key}>{value}</d:{key}>" for key, value in properties.items())
        + "</m:properties></entry>"
    ).encode()


class CandidateReviewTests(unittest.TestCase):
    def test_input_rejection_precedes_network(self):
        for args in [
            ("0", "na", "", "example-app", "1.2.3"),
            ("1", "na", "", "na", ""),
            ("1", "Vendor.App/../../x", "1", "na", ""),
            ("1", "Vendor..App", "1", "na", ""),
            ("1", "Vendor.App", "../bad", "na", ""),
            ("1", "na", "1", "example-app", "1"),
            ("1", "na", "", "x';shell", "1"),
            ("1", "Vendor.App", "", "na", ""),
        ]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                reviewer.review(*args, {}, request=lambda url: self.fail("Unexpected network"))

    def test_duplicate_ids_are_case_insensitive(self):
        catalog = {"existing": {"winget": "Vendor.App", "choco": "example-app"}}
        for args in [("vendor.app", "1", "na", ""), ("na", "", "EXAMPLE-APP", "1")]:
            with self.subTest(args=args), self.assertRaisesRegex(ValueError, "already in catalog"):
                reviewer.review("1", *args, catalog, request=lambda url: self.fail("Unexpected network"))

    def test_winget_evidence_is_pinned_and_plain_source_not_execution(self):
        urls = []
        revision = "a" * 40
        manifest = b"PackageIdentifier: Vendor.App\nPackageVersion: 1.2.3\n"

        def request(url):
            urls.append(url)
            if url.endswith("/commits/master"):
                return json.dumps({"sha": revision}).encode()
            self.assertIn(f"?ref={revision}", url)
            self.assertIn("/manifests/v/Vendor/App/1.2.3/Vendor.App", url)
            return json.dumps({"type": "file", "encoding": "base64",
                               "content": base64.b64encode(manifest).decode()}).encode()

        report = reviewer.review("12", "Vendor.App", "1.2.3", "na", "", {}, request=request)
        self.assertEqual(report["issue"], "https://github.com/fedetomassini/kapsel/issues/12")
        self.assertEqual(report["evidence"]["winget"]["revision"], revision)
        self.assertEqual(len(urls), 3)
        self.assertEqual(report["evidence"]["winget"]["manifests"][0]["text"], manifest.decode())
        self.assertEqual(report["status"], "metadata_collected_manual_review_required")
        self.assertTrue(report["not_verified"])

        def singleton(url):
            if ".installer.yaml" in url:
                raise urllib.error.HTTPError(url, 404, "missing", None, None)
            return request(url)

        self.assertEqual(len(reviewer.review("12", "Vendor.App", "1.2.3", "na", "", {},
                         request=singleton)["evidence"]["winget"]["manifests"]), 1)

    def test_chocolatey_requires_exact_approval_and_retains_warnings(self):
        report = reviewer.review("1", "na", "", "example-app", "1.2.3", {},
                                 request=lambda url: package_xml())
        self.assertEqual(report["evidence"]["chocolatey"]["metadata"]["PackageScanStatus"], "Flagged")
        for data in [
            package_xml(Version="9.9"), package_xml(IsApproved="false"),
            package_xml(PackageStatus="Submitted"),
            package_xml().replace(b">example-app<", b">another-app<"),
            b'<!DOCTYPE entry [<!ENTITY x "expanded">]>' + package_xml(),
            package_xml().decode().encode("utf-16"),
            package_xml().decode().encode("utf-16-le"),
        ]:
            with self.subTest(data=data[:40]), self.assertRaises(ValueError):
                reviewer.review("1", "na", "", "example-app", "1.2.3", {},
                                request=lambda url: data)

    def test_network_origins_redirects_and_size_are_bounded(self):
        for url in ["http://api.github.com/x", "https://evil.test/x",
                    "https://api.github.com.evil.test/x", "https://user@api.github.com/x",
                    "https://api.github.com:444/x"]:
            with self.subTest(url=url), self.assertRaises(ValueError):
                reviewer.fetch(url)
        with self.assertRaises(ValueError):
            reviewer.NoRedirect().redirect_request(None, None, 302, "", {}, "https://evil.test")
        opener = MagicMock()
        response = opener.open.return_value.__enter__.return_value
        response.read.return_value = b"x" * (reviewer.LIMIT + 1)
        with patch.object(reviewer.urllib.request, "build_opener", return_value=opener):
            with self.assertRaisesRegex(ValueError, "size limit"):
                reviewer.fetch("https://api.github.com/x")
        response.read.assert_called_once_with(reviewer.LIMIT + 1)

    def test_token_is_only_sent_to_github(self):
        opener = MagicMock()
        opener.open.return_value.__enter__.return_value.read.return_value = b"{}"
        with patch.dict(reviewer.os.environ, {"GH_TOKEN": "test-only-token"}), \
                patch.object(reviewer.urllib.request, "build_opener", return_value=opener):
            for url, expected in [
                ("https://api.github.com/x", "Bearer test-only-token"),
                ("https://community.chocolatey.org/api/v2/x", None),
            ]:
                reviewer.fetch(url)
                request = opener.open.call_args.args[0]
                self.assertEqual(request.get_header("Authorization"), expected)


if __name__ == "__main__":
    unittest.main()
