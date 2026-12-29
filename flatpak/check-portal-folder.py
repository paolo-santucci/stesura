#!/usr/bin/env python3
"""Runs --check-library-folder in the sandbox on the two kinds of library folder.

The first is Stesura in the documents of the author, which the application may always
use and where a deleted book goes to the system trash (LIB-04). The second is a folder
of the document portal. The file chooser gives the sandbox a folder the same way,
without the window: the folder is registered with the document portal for the
application, which then sees it under /run/user/UID/doc (PKG-04). The trash refuses it.

The documents folder must be configured and must not hold a Stesura folder yet: the
check makes one and leaves it there. Needs a session bus of its own:

    xvfb-run -a dbus-run-session -- python3 flatpak/check-portal-folder.py
"""

import os
import subprocess
import tempfile

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

APP = "io.github.paolo_santucci.Stesura"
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


def check(folder):
    """Runs the check on the folder as the application sees it; returns what it says."""
    done = subprocess.run(
        ["flatpak", "run", "--user", APP, "--check-library-folder", folder],
        check=True, stdout=subprocess.PIPE, text=True,
    )
    print(done.stdout, end="")
    return done.stdout


def check_own_folder():
    documents = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_DOCUMENTS)
    assert documents, "no documents folder is configured"
    folder = os.path.join(documents, "Stesura")
    assert not os.path.lexists(folder), f"{folder} is there already"
    said = check(folder)
    assert "the first start proposes" in said, "the application proposes another folder"
    assert "the system trash takes" in said, "the system trash refused the book"
    assert os.listdir(os.path.join(folder, "books")) == [], "the book was deleted"
    trash = os.path.join(GLib.get_user_data_dir(), "Trash", "info")
    entries = [open(os.path.join(trash, name)).read() for name in os.listdir(trash)]
    assert any("/Stesura/books/" in entry for entry in entries), "the book is in the trash"


def check_granted_folder():
    # Under the home folder: the system trash takes nothing from /tmp.
    with tempfile.TemporaryDirectory(dir=os.path.expanduser("~"), prefix="stesura-check-") as home:
        folder = os.path.join(home, "Romanzi")
        os.mkdir(folder)
        inside = f"/run/user/{os.getuid()}/doc/{grant(folder)}/Romanzi"
        said = check(inside)
        assert {"books", "shelves.toml"} <= set(os.listdir(folder)), os.listdir(folder)
        # A later portal may take the book; until then it must stay.
        kept = os.listdir(os.path.join(folder, "books"))
        assert len(kept) == (0 if "the system trash takes" in said else 1), kept


def main():
    check_own_folder()
    check_granted_folder()


if __name__ == "__main__":
    main()
