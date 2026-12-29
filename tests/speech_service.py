"""A stand-in for Speech Dispatcher, for the checks that drive the application.

It speaks the part of the SSIP protocol that Stesura uses, on a socket of its own, so
that no check makes the computer speak. It begins each text it is given and never ends
one: what is on screen stays until the reading is stopped.
"""
import contextlib
import socketserver
import threading

# The voices it has: name and language.
VOICES = (("Alice", "en"), ("Giulia", "it"))
MODULE = "check"


def address(path):
    """The value of SPEECHD_ADDRESS for the socket at `path`, served or not."""
    return f"unix_socket:{path}"


class Client(socketserver.StreamRequestHandler):
    """Answers the commands of one client until it goes."""

    def handle(self):
        for line in self.rfile:
            command = line.decode().strip()
            if command == "QUIT":
                return
            if command == "SPEAK":
                self.speak()
            elif command == "LIST OUTPUT_MODULES":
                self.answer(f"250-{MODULE}", "250 OK")
            elif command.startswith("LIST SYNTHESIS_VOICES"):
                self.answer(*(f"249-{name}\t{tag}\tnone" for name, tag in VOICES), "249 OK")
            elif command == "CANCEL self":
                self.server.said.append(None)
                self.answer("213 OK")
            else:
                self.answer("200 OK")

    def speak(self):
        self.answer("230 OK")
        text = []
        # The text ends at a line with a full stop alone.
        for line in self.rfile:
            line = line.decode().rstrip("\r\n")
            if line == ".":
                break
            text.append(line)
        said = self.server.said
        said.append("\n".join(text))
        number = len(said)
        self.answer(f"225-{number}", "225 OK")
        # Only the first text after a silence begins.
        if number == 1 or said[-2] is None:
            self.answer(f"701-{number}", "701-1", "701 BEGIN")

    def answer(self, *lines):
        self.wfile.write("".join(f"{line}\r\n" for line in lines).encode())


class Server(socketserver.ThreadingMixIn, socketserver.UnixStreamServer):
    daemon_threads = True

    def handle_error(self, _request, _client_address):
        """A client that goes in the middle of an answer is what the checks do."""


@contextlib.contextmanager
def speech_service(path):
    """Serves on the socket `path`. Yields what was said, `None` for each stop."""
    with Server(str(path), Client) as server:
        server.said = []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield server.said
        finally:
            server.shutdown()
