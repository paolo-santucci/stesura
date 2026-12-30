#!/usr/bin/env python3
"""Checks the built site: python3 check.py <folder of the build>.

Every page has a title, a description and one h1; every link, picture and anchor inside the
site exists; every page has its twin in the other language; the sitemap lists every page; the
structured data is valid JSON; no page loads anything from another site.
"""
import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urldefrag, urljoin, urlparse

SITE = "https://stesura.paolosantucci.com"
LOADS = {"img": ("src", "srcset"), "source": ("srcset",), "script": ("src",), "iframe": ("src",)}


class Page(HTMLParser):
    """What the checks need from one page."""

    def __init__(self, text: str):
        super().__init__()
        self.ids, self.links, self.loads, self.alternates = set(), [], [], {}
        self.meta, self.lang, self.h1, self.no_alt = {}, None, 0, 0
        self.canonical, self.title, self.data = None, "", []
        self._in = None
        self.feed(text)

    def handle_starttag(self, tag, attributes):
        a = dict(attributes)
        if "id" in a:
            self.ids.add(a["id"])
        if tag == "html":
            self.lang = a.get("lang")
        elif tag == "a":
            self.links.append(a["href"])
        elif tag == "h1":
            self.h1 += 1
        elif tag == "meta":
            self.meta[a.get("name") or a.get("property")] = a.get("content")
        elif tag == "link" and a["rel"] == "alternate":
            self.alternates[a["hreflang"]] = a["href"]
        elif tag == "link" and a["rel"] == "canonical":
            self.canonical = a["href"]
        elif tag == "link":
            self.loads.append(a["href"])
        if tag == "img" and "alt" not in a:
            self.no_alt += 1
        for name in LOADS.get(tag, ()):
            for part in (a.get(name) or "").split(","):
                if part.strip():
                    self.loads.append(part.split()[0])
        self._in = "title" if tag == "title" else "data" if a.get("type") == "application/ld+json" else None

    def handle_data(self, text):
        if self._in == "title":
            self.title += text
        elif self._in == "data":
            self.data.append(text)

    def handle_endtag(self, tag):
        self._in = None


def check(folder: Path) -> list[str]:
    pages = {}
    for file in sorted(folder.rglob("*.html")):
        address = "/" + file.relative_to(folder).as_posix().removesuffix("index.html")
        pages[address] = Page(file.read_text(encoding="utf-8"))
    problems, titles, descriptions = [], {}, {}

    def target(base: str, link: str):
        """The page or file of the site that `link` names, or None if it leaves the site."""
        url, anchor = urldefrag(urljoin(SITE + base, link))
        if not url.startswith(SITE + "/"):
            return None
        return unquote(urlparse(url).path), anchor

    for address, page in pages.items():
        def say(what: str):
            problems.append(f"{address}: {what}")

        for link in page.links + page.loads:
            found = target(address, link)
            if found is None:
                if link in page.loads:
                    say(f"loads something from another site: {link}")
                continue
            path, anchor = found
            if path not in pages and not (folder / path.lstrip("/")).is_file():
                say(f"nothing at {link}")
            elif anchor and path in pages and anchor not in pages[path].ids:
                say(f"no anchor for {link}")
        if page.h1 != 1:
            say(f"{page.h1} first-level headings")
        if page.no_alt:
            say(f"{page.no_alt} pictures without alt")
        if address == "/404.html":
            continue
        for name, value, seen, longest in (
            ("title", page.title, titles, 70),
            ("description", page.meta.get("description") or "", descriptions, 165),
        ):
            if not 15 <= len(value) <= longest:
                say(f"{name} of {len(value)} characters")
            if value in seen:
                say(f"the same {name} as {seen[value]}")
            seen[value] = address
        if page.canonical != SITE + address:
            say(f"canonical is {page.canonical}")
        if set(page.alternates) != {"en", "it", "x-default"}:
            say(f"languages {sorted(page.alternates)}")
        elif page.alternates[page.lang] != page.canonical:
            say("does not name itself among its languages")
        else:
            for url in page.alternates.values():
                twin = pages.get(url.removeprefix(SITE))
                if twin is None or twin.alternates != page.alternates:
                    say(f"{url} does not name this page back")
        for block in page.data:
            try:
                json.loads(block)
            except ValueError as error:
                say(f"structured data: {error}")
    listed = set(re.findall(r"<loc>(.*?)</loc>", (folder / "sitemap.xml").read_text(encoding="utf-8")))
    expected = {SITE + address for address in pages if address != "/404.html"}
    problems += [f"sitemap: {url}" for url in sorted(listed ^ expected)]
    print(f"{len(pages)} pages, {sum(len(p.links) for p in pages.values())} links")
    return problems


if __name__ == "__main__":
    found = check(Path(sys.argv[1]))
    print("\n".join(found) or "No problems")
    sys.exit(bool(found))
