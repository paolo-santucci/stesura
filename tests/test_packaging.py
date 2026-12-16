"""Check desktop integration identifiers and staged installation without GTK."""
import configparser
import pathlib
import re
import subprocess
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP_ID = "io.github.paolo_santucci.Stesura"


class PackagingTests(unittest.TestCase):
    def test_identity(self):
        ui = (ROOT / "src/ui.rs").read_text()
        self.assertEqual(re.search(r'const APP_ID: &str = "([^"]+)"', ui)[1], APP_ID)
        desktop = configparser.ConfigParser(interpolation=None)
        desktop.optionxform = str
        desktop.read(ROOT / "data" / f"{APP_ID}.desktop")
        entry = desktop["Desktop Entry"]
        self.assertEqual(entry["Exec"], "stesura")
        self.assertEqual(entry["Icon"], APP_ID)
        self.assertEqual(entry["Type"], "Application")
        self.assertEqual(entry["Terminal"], "false")
        meta = ET.parse(ROOT / "data" / f"{APP_ID}.metainfo.xml").getroot()
        self.assertEqual(meta.findtext("id"), APP_ID)
        self.assertEqual(meta.findtext("launchable"), f"{APP_ID}.desktop")
        self.assertEqual(meta.findtext("project_license"), "GPL-3.0-only")

    def test_staged_install(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            binary = root / "synthetic-binary"
            binary.write_bytes(b"synthetic executable")
            prefix = root / "app"
            subprocess.run(
                ["sh", str(ROOT / "data/install.sh"), str(binary), str(prefix)],
                check=True, cwd=root,
            )
            expected = {
                "bin/stesura": binary,
                f"share/applications/{APP_ID}.desktop": ROOT / "data" / f"{APP_ID}.desktop",
                f"share/metainfo/{APP_ID}.metainfo.xml": ROOT / "data" / f"{APP_ID}.metainfo.xml",
                f"share/icons/hicolor/scalable/apps/{APP_ID}.svg": ROOT / "design/icons/stesura.svg",
                f"share/icons/hicolor/symbolic/apps/{APP_ID}-symbolic.svg": ROOT / "design/icons/stesura-symbolic.svg",
            }
            actual = {str(p.relative_to(prefix)) for p in prefix.rglob("*") if p.is_file()}
            self.assertEqual(actual, set(expected))
            for relative, source in expected.items():
                self.assertEqual((prefix / relative).read_bytes(), source.read_bytes())
            installed_icon = prefix / f"share/icons/hicolor/scalable/apps/{APP_ID}.svg"
            self.assertEqual(ET.parse(installed_icon).getroot().tag, "{http://www.w3.org/2000/svg}svg")
            self.assertTrue((prefix / "bin/stesura").stat().st_mode & 0o111)


if __name__ == "__main__":
    unittest.main()
