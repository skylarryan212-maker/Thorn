"""Offline ZIP regression test with fixed build products and a stand-in WASI SDK."""
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import zipfile

import package


BINARY = "lap_viewer.exe" if sys.platform == "win32" else "lap_viewer"
NOTICES = ("LICENSE", "LICENSE-APACHE", "LICENSE-APACHE-LLVM", "LICENSE-MIT",
           "libc-top-half/musl/COPYRIGHT", "libc-bottom-half/cloudlibc/LICENSE")


class PackageTest(unittest.TestCase):
    def check_copy(self, base, web, stamp, mode):
        root = base / "examples/lap_viewer"
        target = root / "target"
        if web:
            files = {"notices/wasi-libc/" + n: base / "lib/libc/wasi" / n for n in NOTICES}
            files.update({n: root / "web" / n for n in ("index.html", "viewer.css", "viewer.mjs", "engine.mjs")})
            files.update({n: target / n for n in ("thorn.mjs", "lap_viewer.wasm")})
        else:
            files = {"viewer.pyw": root / "viewer.pyw", BINARY: target / BINARY}
        files.update({"sample.csv": root / "sample.csv", "LICENSE": base / "LICENSE"})
        for name, path in files.items():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(name.encode() + b"\x00\xff")
            path.chmod(mode)
            os.utime(path, (stamp, stamp))
        (target / "stale").write_bytes(b"not a member")
        dest = target / ("web.zip" if web else "desktop-" + sys.platform + ".zip")
        sdk = SimpleNamespace(__file__=str(base / "__init__.py"))
        with (patch.multiple(package, ROOT=root, TARGET=target), patch.dict(sys.modules, ziglang=sdk),
              patch("time.time", return_value=stamp), patch("subprocess.run") as build):
            package.package("thorn", web)
            flags = ["--web"] if web else []
            build.assert_called_once_with(["thorn", "build", *flags], cwd=root, check=True)
            original = dest.read_bytes()
            package.package("thorn", web)
            self.assertEqual(dest.read_bytes(), original)
            with zipfile.ZipFile(dest) as archive:
                self.assertEqual(archive.namelist(), [*files, "START.txt"])
                for name, path in files.items():
                    self.assertEqual(archive.read(name), path.read_bytes())
                self.assertIn(b"http.server" if web else b"python viewer.pyw", archive.read("START.txt"))
                for entry in archive.infolist():
                    self.assertEqual(entry.date_time, (1980, 1, 1, 0, 0, 0))
                    self.assertEqual(entry.compress_type, zipfile.ZIP_DEFLATED)
                    self.assertEqual(entry.create_system, 3)
                    expected = 0o100755 if entry.filename == BINARY else 0o100644
                    self.assertEqual(entry.external_attr >> 16, expected)

            sample = files["sample.csv"]
            sample.write_bytes(b"X" + sample.read_bytes()[1:])
            os.utime(sample, (stamp, stamp))
            package.package("thorn", web)
            changed = dest.read_bytes()
            self.assertNotEqual(changed, original)
            with zipfile.ZipFile(dest) as archive:
                self.assertEqual(archive.read("sample.csv"), sample.read_bytes())

            files["LICENSE"].unlink()  # Fail after earlier members have been written.
            with self.assertRaises(FileNotFoundError):
                package.package("thorn", web)
            self.assertEqual(dest.read_bytes(), changed)
        return original

    def test_repeatable(self):
        for web in (False, True):
            with self.subTest(web=web), tempfile.TemporaryDirectory() as folder:
                first = self.check_copy(Path(folder) / "a", web, 946728000, 0o600)
                second = self.check_copy(Path(folder) / "another copy", web, 1704110400, 0o755)
                self.assertEqual(first, second)


if __name__ == "__main__":
    unittest.main()
