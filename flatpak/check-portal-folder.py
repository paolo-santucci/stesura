#!/usr/bin/env python3
"""Runs --check-library-folder in the sandbox on a folder of the document portal.

The file chooser gives the sandbox a folder the same way, without the window: the
folder is registered with the document portal for the application, which then sees
it under /run/user/UID/doc (PKG-04). Needs a session bus of its own:

    xvfb-run -a dbus-run-session -- python3 flatpak/check-portal-folder.py
"""

import os
import subprocess
import tempfile

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

APP = "io.github.paolosantucci.Stesura"
PORTAL = "org.freedesktop.portal.Documents"
# Reuse an entry, keep it after a restart, export a directory: the flags of the
# folder chooser.
FLAGS = 1 | 2 | 8
PERMISSIONS = ["read", "write", "grant-permissions"]


def grant(folder):
    """Registers the folder for the application and returns its document id."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    descriptors = Gio.UnixFDList.new()
    descriptor = os.open(folder, os.O_PATH | os.O_CLOEXEC)
    index = descriptors.append(descriptor)
    os.close(descriptor)
    reply, _ = bus.call_with_unix_fd_list_sync(
        PORTAL, "/org/freedesktop/portal/documents", PORTAL, "AddFull",
        GLib.Variant("(ahusas)", ([index], FLAGS, APP, PERMISSIONS)),
        None, Gio.DBusCallFlags.NONE, -1, descriptors,
    )
    return reply.unpack()[0][0]


def main():
    # Under the home folder: the system trash takes nothing from /tmp.
    with tempfile.TemporaryDirectory(dir=os.path.expanduser("~"), prefix="stesura-check-") as home:
        folder = os.path.join(home, "Romanzi")
        os.mkdir(folder)
        inside = f"/run/user/{os.getuid()}/doc/{grant(folder)}/Romanzi"
        subprocess.run(
            ["flatpak", "run", "--user", APP, "--check-library-folder", inside], check=True
        )
        assert sorted(os.listdir(folder)) == ["books", "shelves.toml"], os.listdir(folder)
        assert os.listdir(os.path.join(folder, "books")) == [], "the book is in the trash"


if __name__ == "__main__":
    main()
