"""Unit and integration tests for fatrag reference scripts (stdlib only)."""
import hashlib
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
SCRIPTS = REPO_ROOT / "scripts"
sys.path.insert(0, str(SCRIPTS))

import frontmatter  # noqa: E402


def run_script(name, *args):
    return subprocess.run(
        [sys.executable, str(SCRIPTS / name), *args],
        capture_output=True,
        text=True,
        check=False,
    )


def write_pack(root, pid, *, title="Title", keywords="[alpha]", related="[]",
               source=None, parent=None, summary=None, classification=None,
               updated=None, modality=None, asset=None, asset_sha256=None,
               mime=None, body=None):
    src = f"[src-{pid}]" if source is None else source
    lines = [
        "---",
        f"id: {pid}",
        f"title: {title}",
        f"keywords: {keywords}",
        f"related: {related}",
        f"source: {src}",
    ]
    if parent is not None:
        lines.append(f"parent: {parent}")
    if summary is not None:
        lines.append(f"summary: {summary}")
    if classification is not None:
        lines.append(f"classification: {classification}")
    if updated is not None:
        lines.append(f"updated: {updated}")
    if modality is not None:
        lines.append(f"modality: {modality}")
    if asset is not None:
        lines.append(f"asset: {asset}")
    if asset_sha256 is not None:
        lines.append(f"asset_sha256: {asset_sha256}")
    if mime is not None:
        lines.append(f"mime: {mime}")
    lines.append("---")
    lines.append(body if body is not None else ("body " * 120))
    (root / "packs").mkdir(exist_ok=True)
    (root / "packs" / f"{pid}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


class TestFrontmatter(unittest.TestCase):
    def test_inline_list_with_quoted_commas_and_empty(self):
        text = '---\nid: p1\ntitle: "Hello, World"\nkeywords: [alpha, "beta, gamma", \'delta\']\nrelated: []\n---\nbody\n'
        fm, body = frontmatter.parse_pack(text, strict=True)
        self.assertEqual(fm["id"], "p1")
        self.assertEqual(fm["title"], "Hello, World")
        self.assertEqual(fm["keywords"], ["alpha", "beta, gamma", "delta"])
        self.assertEqual(fm["related"], [])
        self.assertEqual(body, "body\n")

    def test_yaml_block_list_bom_and_crlf(self):
        text = "\ufeff---\r\nid: p1\r\nkeywords:\r\n  - one\r\n  - two\r\n---\r\nline1\r\n----\r\nline2\r\n"
        fm, body = frontmatter.parse_pack(text, strict=True)
        self.assertEqual(fm["keywords"], ["one", "two"])
        self.assertIn("----", body)

    def test_strict_errors(self):
        with self.assertRaises(frontmatter.FrontmatterError):
            frontmatter.parse_pack("---\nid: p1\nbad line without colon\n---\n", strict=True)
        with self.assertRaises(frontmatter.FrontmatterError):
            frontmatter.parse_pack("---\nid: p1\n----\n", strict=True)
        with self.assertRaises(frontmatter.FrontmatterError):
            frontmatter.parse_pack("---\nid: p1\nkeywords: [a, b\n---\n", strict=True)

    def test_validators(self):
        self.assertEqual(frontmatter.parse_parent_segments("sales"), ["sales"])
        self.assertEqual(frontmatter.parse_parent_segments("sales/orders"), ["sales", "orders"])
        self.assertIsNone(frontmatter.parse_parent_segments("../evil"))
        self.assertIsNone(frontmatter.parse_parent_segments("a/b/c"))
        self.assertIsNone(frontmatter.parse_parent_segments("Sales"))
        self.assertTrue(frontmatter.is_valid_date("2026-12-06"))
        self.assertFalse(frontmatter.is_valid_date("2026-02-30"))


class TestBuildIndexAndValidate(unittest.TestCase):
    def test_empty_related_and_excluded_source_pass(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            write_pack(root, "pack-a", title="Pack A", related="[]", classification="public")
            (root / "MANIFEST.json").write_text(json.dumps({
                "sources": [
                    {"id": "src-pack-a", "locator": "a.txt", "covered_by": ["pack-a"]},
                    {"id": "src-pii", "locator": "pii.csv", "covered_by": [], "excluded": "PII"},
                ]
            }), encoding="utf-8")

            r_idx = run_script("build_index.py", str(root))
            self.assertEqual(r_idx.returncode, 0, r_idx.stderr)
            r_val = run_script("validate.py", str(root), "--json")
            self.assertEqual(r_val.returncode, 0, r_val.stdout)
            data = json.loads(r_val.stdout)
            self.assertTrue(data["ok"])
            self.assertEqual(data["excluded"], 1)

    def test_three_level_hierarchy_and_stale_cleanup(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            write_pack(root, "p-top", title="Top Pack", summary="Top summary")
            write_pack(root, "p-dom", title="Domain Pack", parent="sales")
            write_pack(root, "p-sub", title="Sub Pack", parent="sales/orders")
            (root / "MANIFEST.json").write_text(json.dumps({
                "sources": [
                    {"id": "src-p-top", "locator": "t", "covered_by": ["p-top"]},
                    {"id": "src-p-dom", "locator": "d", "covered_by": ["p-dom"]},
                    {"id": "src-p-sub", "locator": "s", "covered_by": ["p-sub"]},
                ]
            }), encoding="utf-8")
            # Pre-create a stale sub-index file
            (root / "index").mkdir()
            (root / "index" / "stale.md").write_text("# stale\n", encoding="utf-8")

            r_idx = run_script("build_index.py", str(root))
            self.assertEqual(r_idx.returncode, 0, r_idx.stderr)
            self.assertFalse((root / "index" / "stale.md").exists())
            self.assertTrue((root / "index" / "sales.md").is_file())
            self.assertTrue((root / "index" / "sales" / "orders.md").is_file())

            r_val = run_script("validate.py", str(root))
            self.assertEqual(r_val.returncode, 0, r_val.stdout)

    def test_parent_path_traversal_rejected(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            write_pack(root, "evil", parent="../../escaped")
            r = run_script("build_index.py", str(root))
            self.assertEqual(r.returncode, 1)
            self.assertFalse((root.parent / "escaped.md").exists())

    def test_broken_index_link_and_multihop_related_bfs(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            write_pack(root, "p1", related="[p2]")
            write_pack(root, "p2", related="[p3]")
            write_pack(root, "p3", related="[p4]")
            write_pack(root, "p4", related="[]")
            (root / "MANIFEST.json").write_text(json.dumps({
                "sources": [
                    {"id": f"src-p{i}", "locator": str(i), "covered_by": [f"p{i}"]}
                    for i in range(1, 5)
                ]
            }), encoding="utf-8")
            run_script("build_index.py", str(root))
            # Point INDEX.md only to p1 plus a broken link
            (root / "INDEX.md").write_text(
                "# INDEX\n\n- [P1](packs/p1.md)\n- [Missing](index/missing.md)\n",
                encoding="utf-8",
            )
            r = run_script("validate.py", str(root), "--json")
            self.assertEqual(r.returncode, 1)
            data = json.loads(r.stdout)
            fails = "\n".join(data["failures"])
            # p3 is 3 hops away (INDEX -> p1 -> p2 -> p3), so NOT an orphan
            self.assertNotIn("p3:", fails)
            # p4 is 4 hops away -> fails max hops
            self.assertIn("p4: 4 hops", fails)
            # broken link in INDEX.md is caught
            self.assertIn("broken link 'index/missing.md'", fails)

    def test_enterprise_requires_classification_and_runs_scan(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            fake_key = "AKIA" + "0123456789ABCDEF"
            write_pack(root, "p1", body=("x" * 520) + f"\nkey={fake_key}\n")
            (root / "MANIFEST.json").write_text(json.dumps({
                "sources": [{"id": "src-p1", "locator": "a", "covered_by": ["p1"]}]
            }), encoding="utf-8")
            run_script("build_index.py", str(root))

            r_std = run_script("validate.py", str(root))
            self.assertEqual(r_std.returncode, 0, r_std.stdout)

            r_ent = run_script("validate.py", str(root), "--enterprise", "--json")
            self.assertEqual(r_ent.returncode, 1)
            data = json.loads(r_ent.stdout)
            joined = "\n".join(data["failures"])
            self.assertIn("missing required 'classification'", joined)
            self.assertIn("aws_access_key", joined)
            # Raw secret must never appear in output
            self.assertNotIn(fake_key, r_ent.stdout)


class TestSearchAndGet(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        write_pack(
            self.root, "p-pub", title="Sales ＡＢＣ Guide",
            keywords="[売上, --json]", related="[p-int]",
            parent="sales/orders", classification="public",
        )
        write_pack(
            self.root, "p-int", title="Internal Orders",
            keywords="[売上, 内部]", related="[]",
            parent="sales/orders", classification="internal",
        )
        write_pack(
            self.root, "p-hr", title="HR Policy",
            keywords="[売上, 人事]", related="[]",
            parent="hr", classification="confidential",
        )
        run_script("build_index.py", str(self.root))

    def tearDown(self):
        self.tmp.cleanup()

    def test_search_nfkc_and_filters(self):
        r = run_script("search.py", str(self.root), "--json", "abc", "売上")
        self.assertEqual(r.returncode, 0)
        ids = [p["id"] for p in json.loads(r.stdout)["packs"]]
        self.assertEqual(ids, ["p-pub"])

        r2 = run_script(
            "search.py", str(self.root), "--json",
            "--parent", "sales", "--max-classification", "public", "売上",
        )
        self.assertEqual(r2.returncode, 0)
        ids2 = [p["id"] for p in json.loads(r2.stdout)["packs"]]
        self.assertEqual(ids2, ["p-pub"])

        # Literal --json keyword after --
        r3 = run_script("search.py", str(self.root), "--json", "--", "--json")
        self.assertEqual(r3.returncode, 0)
        self.assertEqual([p["id"] for p in json.loads(r3.stdout)["packs"]], ["p-pub"])

        # Unknown option -> exit 2
        r4 = run_script("search.py", str(self.root), "--bogus", "売上")
        self.assertEqual(r4.returncode, 2)

    def test_get_related_and_classification(self):
        r = run_script("get.py", str(self.root), "p-pub", "--related")
        self.assertEqual(r.returncode, 0)
        self.assertIn("=== pack: p-pub ===", r.stdout)
        self.assertIn("=== pack: p-int ===", r.stdout)

        # Restricting to public skips internal related pack
        r_pub = run_script(
            "get.py", str(self.root), "p-pub", "--related",
            "--max-classification", "public",
        )
        self.assertEqual(r_pub.returncode, 0)
        self.assertNotIn("Internal Orders", r_pub.stdout)

        # Direct fetch of confidential pack denied for internal clearance
        r_deny = run_script(
            "get.py", str(self.root), "p-hr", "--max-classification", "internal",
        )
        self.assertEqual(r_deny.returncode, 1)

        # Path traversal pack id rejected
        r_trav = run_script("get.py", str(self.root), "../README")
        self.assertEqual(r_trav.returncode, 1)


class TestDiffManifest(unittest.TestCase):
    def test_diff_added_modified_removed_unchanged(self):
        with tempfile.TemporaryDirectory() as d:
            old_p = Path(d) / "old.json"
            new_p = Path(d) / "new.json"
            old_p.write_text(json.dumps({"sources": [
                {"id": "s-same", "sha256": "aaa"},
                {"id": "s-mod", "sha256": "111"},
                {"id": "s-del", "sha256": "222"},
            ]}), encoding="utf-8")
            new_p.write_text(json.dumps({"sources": [
                {"id": "s-same", "sha256": "aaa"},
                {"id": "s-mod", "sha256": "999"},
                {"id": "s-add", "sha256": "333"},
            ]}), encoding="utf-8")

            r = run_script("diff_manifest.py", str(old_p), str(new_p), "--json")
            self.assertEqual(r.returncode, 0)
            data = json.loads(r.stdout)
            self.assertEqual(data["added"], ["s-add"])
            self.assertEqual(data["modified"], ["s-mod"])
            self.assertEqual(data["removed"], ["s-del"])
            self.assertEqual(data["unchanged"], ["s-same"])


class TestMultimodal(unittest.TestCase):
    def test_valid_local_and_external_multimodal_packs(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "assets").mkdir()
            img_bytes = b"\x89PNG\r\n\x1a\nfake-image-data"
            (root / "assets" / "er.png").write_bytes(img_bytes)
            img_sha = hashlib.sha256(img_bytes).hexdigest()

            write_pack(
                root, "er-diagram", title="受注 ER 図",
                keywords="[受注, ER図]", modality="image",
                asset="assets/er.png", asset_sha256=img_sha, mime="image/png",
                classification="internal",
            )
            write_pack(
                root, "meeting-audio", title="受注仕様レビュー音声",
                keywords="[受注, 音声]", modality="audio",
                asset="https://storage.example.com/audio/meeting-01.mp3",
                mime="audio/mpeg", classification="internal",
            )
            write_pack(
                root, "plain-doc", title="受注テキスト仕様",
                keywords="[受注, 仕様]", classification="public",
            )
            (root / "MANIFEST.json").write_text(json.dumps({
                "sources": [
                    {"id": "src-er-diagram", "locator": "assets/er.png", "covered_by": ["er-diagram"]},
                    {"id": "src-meeting-audio", "locator": "https://storage.example.com/audio/meeting-01.mp3", "covered_by": ["meeting-audio"]},
                    {"id": "src-plain-doc", "locator": "spec.md", "covered_by": ["plain-doc"]},
                ]
            }), encoding="utf-8")

            r_idx = run_script("build_index.py", str(root))
            self.assertEqual(r_idx.returncode, 0, r_idx.stderr)
            index_md = (root / "INDEX.md").read_text(encoding="utf-8")
            self.assertIn("[image]", index_md)
            self.assertIn("[audio]", index_md)

            r_val = run_script("validate.py", str(root), "--enterprise", "--json")
            self.assertEqual(r_val.returncode, 0, r_val.stdout)
            self.assertTrue(json.loads(r_val.stdout)["ok"])

            # search --modality filters
            r_img = run_script("search.py", str(root), "--json", "--modality", "image", "受注")
            self.assertEqual(r_img.returncode, 0)
            self.assertEqual([p["id"] for p in json.loads(r_img.stdout)["packs"]], ["er-diagram"])

            r_txt = run_script("search.py", str(root), "--json", "--modality", "text", "受注")
            self.assertEqual(r_txt.returncode, 0)
            self.assertEqual([p["id"] for p in json.loads(r_txt.stdout)["packs"]], ["plain-doc"])

            # get --asset-path
            r_path = run_script("get.py", str(root), "er-diagram", "--asset-path")
            self.assertEqual(r_path.returncode, 0)
            self.assertEqual(Path(r_path.stdout.strip()).resolve(), (root / "assets" / "er.png").resolve())

            r_uri = run_script("get.py", str(root), "meeting-audio", "--asset-path")
            self.assertEqual(r_uri.returncode, 0)
            self.assertEqual(r_uri.stdout.strip(), "https://storage.example.com/audio/meeting-01.mp3")

            # classification denial on --asset-path
            r_deny = run_script("get.py", str(root), "er-diagram", "--asset-path", "--max-classification", "public")
            self.assertEqual(r_deny.returncode, 1)

    def test_multimodal_validation_failures(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "assets").mkdir()
            (root / "assets" / "doc.pdf").write_bytes(b"%PDF-1.7 test")

            # 1. non-text without asset
            write_pack(root, "no-asset", modality="pdf")
            # 2. asset escaping assets/
            write_pack(root, "escape-asset", modality="image", asset="../outside.png")
            # 3. asset_sha256 mismatch
            write_pack(root, "bad-sha", modality="pdf", asset="assets/doc.pdf", asset_sha256="0" * 64)
            (root / "MANIFEST.json").write_text(json.dumps({
                "sources": [
                    {"id": "src-no-asset", "locator": "1", "covered_by": ["no-asset"]},
                    {"id": "src-escape-asset", "locator": "2", "covered_by": ["escape-asset"]},
                    {"id": "src-bad-sha", "locator": "3", "covered_by": ["bad-sha"]},
                ]
            }), encoding="utf-8")
            run_script("build_index.py", str(root))

            r = run_script("validate.py", str(root), "--json")
            self.assertEqual(r.returncode, 1)
            fails = "\n".join(json.loads(r.stdout)["failures"])
            self.assertIn("requires 'asset' field", fails)
            self.assertIn("must reside inside assets/", fails)
            self.assertIn("asset_sha256 mismatch", fails)


if __name__ == "__main__":
    unittest.main()
