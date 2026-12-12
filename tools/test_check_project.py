"""Version consistency checks use only a minimal project on disk."""
from pathlib import Path
import tempfile
import unittest

from check_project import check_metadata


class MetadataTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        package = 'name = "sample"\nversion = "1.2.3"\n'
        self.files = {
            "Cargo.toml": '[package]\n' + package + 'repository = "https://example.org/lib"\n',
            "Cargo.lock": '[[package]]\n' + package,
            "README.md": "# Sample\n\n## Status\n\n`1.2.3`\n",
            "readme_zh.md": "# 示例\n\n## 当前状态\n\n`1.2.3`\n",
            "CHANGELOG.md": (
                "## [Unreleased]\n\n## [1.2.3] - 2026-12-12\n\n## [1.2.2] - 2026-11-30\n\n"
                "[Unreleased]: https://example.org/lib/compare/v1.2.3...HEAD\n"
                "[1.2.3]: https://example.org/lib/compare/v1.2.2...v1.2.3\n"
            ),
        }
        for name, content in self.files.items():
            (self.root / name).write_text(content, encoding="utf-8")

    def test_consistent_project(self):
        self.assertEqual(check_metadata(self.root)["version"], "1.2.3")

    def test_stale_status_or_lockfile(self):
        for name in ("README.md", "readme_zh.md", "Cargo.lock"):
            with self.subTest(name=name):
                path = self.root / name
                path.write_text(self.files[name].replace("1.2.3", "1.2.2"), encoding="utf-8")
                with self.assertRaises(ValueError):
                    check_metadata(self.root)
                path.write_text(self.files[name], encoding="utf-8")

    def test_bad_heading_date_or_comparison(self):
        for old, new in (("## [Unreleased]", "## [1.2.4]"), ("2026-12-12", "2026-02-30"),
                         ("2026-12-12", "20261212"), ("v1.2.2...", "v1.2.1..."),
                         ("...HEAD", "...main"), ("## [1.2.2]", "## [1.2.3]")):
            with self.subTest(new=new), self.assertRaises(ValueError):
                change = self.files["CHANGELOG.md"].replace(old, new)
                (self.root / "CHANGELOG.md").write_text(change, encoding="utf-8")
                check_metadata(self.root)
