"""The published beta installs from its link and follows new builds (PKG-01, PKG-07).

Uses a synthetic application, a throwaway key and a throwaway Flatpak installation.
Needs flatpak, ostree, gpg and a session bus: `dbus-run-session -- python3 <this file>`.
Flatpak also asks the system bus about parental controls. In the development container,
which has none, start it with DBUS_SYSTEM_BUS_ADDRESS set to the address of the session bus.
"""
import functools
import http.server
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import threading
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP_ID = "io.github.paolo_santucci.Stesura"
METADATA = f"""[Application]
name={APP_ID}
runtime=org.gnome.Platform/x86_64/50
sdk=org.gnome.Sdk/x86_64/50
command=stesura
"""


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_args):
        pass


class MovedHandler(QuietHandler):
    """The address before a custom domain: GitHub Pages answers 301 for every path of it."""

    new_address = ""

    def do_GET(self):
        self.send_response(301)
        self.send_header("Location", self.new_address + self.path)
        self.end_headers()


class BetaChannelTests(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        self.site = self.dir / "site"
        self.env = {
            **os.environ,
            "FLATPAK_USER_DIR": str(self.dir / "installation"),
            "GNUPGHOME": str(self.dir / "gnupg"),
        }
        (self.dir / "gnupg").mkdir(mode=0o700)
        self.addCleanup(self.run_command, "gpgconf", "--kill", "all")
        self.url = self.serve(functools.partial(QuietHandler, directory=str(self.site)))
        self.env["FLATPAK_GPG_PRIVATE_KEY"] = self.new_key("Beta")

    def serve(self, handler):
        """Serve until the end of the test; the address."""
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return f"http://127.0.0.1:{server.server_port}"

    def run_command(self, *command, check=True):
        result = subprocess.run(command, env=self.env, capture_output=True, text=True)
        if check:
            self.assertEqual(result.returncode, 0, f"{command}\n{result.stdout}{result.stderr}")
        return result

    def new_key(self, name):
        self.run_command("gpg", "--batch", "--passphrase", "", "--quick-generate-key", name, "rsa3072", "sign", "never")
        return self.run_command("gpg", "--batch", "--armor", "--export-secret-keys", name).stdout

    def publish(self, build):
        """Serve one build, in place of the one before, as the workflow does."""
        app = self.dir / f"app-{build}"
        (app / "files/bin").mkdir(parents=True)
        (app / "export").mkdir()
        (app / "metadata").write_text(METADATA)
        (app / "files/bin/stesura").write_text(build)
        repo, bundle = self.dir / f"repo-{build}", self.dir / f"{build}.flatpak"
        self.run_command("flatpak", "build-export", f"--timestamp=2026-01-01T00:00:0{build}Z", repo, app, "beta")
        self.run_command("flatpak", "build-bundle", repo, bundle, APP_ID, "beta")
        shutil.rmtree(self.site, ignore_errors=True)
        self.run_command("sh", ROOT / "flatpak/publish-beta.sh", bundle, self.site, self.url)

    def install(self, address=None):
        self.run_command(
            "flatpak", "install", "--user", "-y", "--no-deps", "--from",
            f"{address or self.url}/stesura-beta.flatpakref",
        )

    def update(self, check=True):
        return self.run_command("flatpak", "update", "--user", "-y", "--no-deps", check=check)

    def installed_build(self):
        location = self.run_command("flatpak", "info", "--user", "--show-location", APP_ID).stdout.strip()
        return (pathlib.Path(location) / "files/bin/stesura").read_text()

    def test_an_installed_build_is_updated_to_the_new_one(self):
        self.publish("1")
        self.install()
        self.assertEqual(self.installed_build(), "1")
        self.publish("2")
        self.update()
        self.assertEqual(self.installed_build(), "2")

    def test_an_installation_follows_the_channel_to_a_custom_domain(self):
        """The link names the address of GitHub, which sends to the domain of the site."""
        domain = self.url
        moved = type("Moved", (MovedHandler,), {"new_address": domain})
        self.url = self.serve(moved)
        self.publish("1")
        self.install()
        self.assertEqual(self.installed_build(), "1")
        self.publish("2")
        self.update()
        self.assertEqual(self.installed_build(), "2")

    def test_the_link_may_be_a_redirect_to_the_file(self):
        """A release of GitHub answers with the address of its storage."""
        self.publish("1")
        release = type("Release", (MovedHandler,), {"new_address": self.url})
        self.install(self.serve(release))
        self.assertEqual(self.installed_build(), "1")

    def test_the_file_of_the_link_does_not_change_with_a_build(self):
        """The release keeps its file, and the count of its downloads goes on."""
        self.publish("1")
        first = (self.site / "stesura-beta.flatpakref").read_bytes()
        self.publish("2")
        self.assertEqual((self.site / "stesura-beta.flatpakref").read_bytes(), first)

    def test_a_build_signed_with_another_key_is_refused(self):
        self.publish("1")
        self.install()
        key = self.env["FLATPAK_GPG_PRIVATE_KEY"]
        self.env["FLATPAK_GPG_PRIVATE_KEY"] = self.new_key("Stranger")
        self.publish("2")
        # Flatpak only warns when an installed application cannot be checked.
        self.update(check=False)
        self.assertEqual(self.installed_build(), "1")
        # The key alone made the difference: with the first one the update comes.
        self.env["FLATPAK_GPG_PRIVATE_KEY"] = key
        self.publish("3")
        self.update()
        self.assertEqual(self.installed_build(), "3")

    def test_the_manifest_builds_the_branch_of_the_channel(self):
        manifest = json.loads((ROOT / "flatpak" / f"{APP_ID}.json").read_text())
        self.assertEqual(manifest["branch"], "beta")


if __name__ == "__main__":
    unittest.main()
