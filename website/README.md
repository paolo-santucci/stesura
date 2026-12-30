# The site of Stesura

The site and the manual, in English and Italian, for <https://stesura.paolosantucci.com>: Jekyll, with a theme of its own in the style of GNOME, after [paolo-santucci/website](https://github.com/paolo-santucci/website).

## Work on it

```sh
cd website
bundle install
bundle exec jekyll serve     # http://localhost:4000
./build.sh /tmp/site         # what CI runs: the build, then check.py
```

`check.py` looks for broken links and anchors, pages without a twin in the other language, missing or repeated titles and descriptions, and anything loaded from another site.

## Publish it

A merge to `main` publishes it, together with the beta: see [docs/BETA.md](../docs/BETA.md). A pull request only builds and checks it (`.github/workflows/site.yml`), and keeps the result as the artifact `stesura-site`.

## Change the video

The identifier of the video on YouTube, its date and its chapters are in `_data/video.yml`, and its thumbnail is `assets/img/video.jpg`. Without an identifier the page shows a still and says that the video is coming. YouTube is contacted only when a reader presses play.

## Where things are

| Folder or file | Holds |
|---|---|
| `_data/home/{en,it}.yml` | The words of the home page |
| `_data/strings.yml` | The words of the header, the footer and the buttons |
| `_manual/en`, `_manual/it` | The chapters of the manual. Two chapters with the same `ref` are the same page in the two languages |
| `install/`, `it/installa/` | The installation page |
| `assets/css/main.scss` | The theme: the libadwaita colors, and those of the page from `docs/canon/ui-design-bible.md` |
| `assets/img/{en,it}`, `_data/images.json` | Pictures of the real application, 1120 and 2240 pixels wide, or cut around a dialog |

Links between pages are relative, so that the site works both on the domain and below `paolo-santucci.github.io/stesura/`. Canonical addresses, the sitemap and the social cards always name the domain.

The pictures were taken from a release build with the invented book of the tests, 1440 x 810 at double density. When a screen of the application changes, take its picture again.

Fonts: Adwaita Sans and Gelasio, both under the SIL Open Font License, in `assets/fonts` with their licenses.
