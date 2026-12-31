// The site works without this file. It adds the theme button, the video, the page that
// answers Enter and the copy buttons.
const root = document.documentElement;
const systemDark = matchMedia("(prefers-color-scheme: dark)");

/* Theme: the system decides, until the reader asks for the other one. */
function applyTheme() {
  const theme = root.dataset.theme;
  for (const source of document.querySelectorAll("source[data-theme]")) {
    source.media = !theme ? "(prefers-color-scheme: dark)" : theme === "dark" ? "all" : "not all";
  }
}
function setTheme(theme) {
  if (theme) root.dataset.theme = theme; else delete root.dataset.theme;
  applyTheme();
}
const themeButton = document.getElementById("theme");
themeButton.hidden = false;
themeButton.addEventListener("click", () => {
  const system = systemDark.matches ? "dark" : "light";
  const target = (root.dataset.theme ?? system) === "dark" ? "light" : "dark";
  const stored = target === system ? null : target;
  setTheme(stored);
  try {
    if (stored) localStorage.setItem("theme", stored); else localStorage.removeItem("theme");
  } catch { /* Storage is blocked: the choice lasts for this page. */ }
});
addEventListener("storage", (event) => { if (event.key === "theme") setTheme(event.newValue); });
applyTheme();

/* Language: the button of the header is a choice, and the bare address remembers it. */
document.querySelector(".header-end a[hreflang]")?.addEventListener("click", (event) => {
  try { localStorage.setItem("lang", event.currentTarget.hreflang); } catch { /* Storage is blocked. */ }
});

/* Manual: the list of chapters starts closed when it sits above the text. */
const contents = document.querySelector(".sidebar details");
if (contents && matchMedia("(max-width: 960px)").matches) contents.open = false;

/* Video: YouTube is contacted only after a click. */
const player = document.querySelector(".player[data-id]");
if (player) {
  const play = (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    const frame = document.createElement("iframe");
    const at = event.currentTarget.dataset.at ?? 0;
    frame.src = `https://www.youtube-nocookie.com/embed/${player.dataset.id}?autoplay=1&rel=0&start=${at}&hl=${player.dataset.lang}`;
    frame.title = player.dataset.title;
    frame.allow = "autoplay; encrypted-media; picture-in-picture; fullscreen";
    frame.referrerPolicy = "strict-origin-when-cross-origin";
    player.replaceChildren(frame);
    frame.focus();
  };
  player.querySelector(".play").addEventListener("click", play);
  for (const chapter of document.querySelectorAll(".chapters a")) chapter.addEventListener("click", play);
}

/* Enter: once a paragraph, twice a scene break, three times a chapter. */
const sheets = document.querySelector(".sheets");
if (sheets) {
  const start = sheets.innerHTML;
  const button = document.querySelector(".press button");
  const steps = [...document.querySelectorAll(".steps li")];
  const status = document.querySelector("#enter [role=status]");
  const paragraph = (text, name) => {
    const p = document.createElement("p");
    if (name) p.className = name;
    p.textContent = text;
    return p;
  };
  let presses = 0;
  button.hidden = false;
  button.addEventListener("click", () => {
    presses = presses === 3 ? 0 : presses + 1;
    sheets.innerHTML = start;
    if (presses) {
      const caret = sheets.querySelector(".caret");
      const sheet = sheets.querySelector(".sheet");
      const empty = paragraph("");
      if (presses === 2) sheet.append(paragraph("***", "break"));
      if (presses === 3) {
        const next = sheet.cloneNode();
        next.append(paragraph(sheets.dataset.chapter, "head"), empty);
        sheets.append(next);
      } else sheet.append(empty);
      empty.append(caret);
    }
    steps.forEach((step, index) => step.classList.toggle("now", index === presses - 1));
    status.textContent = presses ? steps[presses - 1].querySelector("strong").textContent : "";
  });
}

/* Copy buttons */
for (const button of document.querySelectorAll("[data-copy]")) {
  if (!navigator.clipboard) continue;
  const label = button.textContent;
  button.hidden = false;
  button.addEventListener("click", async () => {
    await navigator.clipboard.writeText(button.previousElementSibling.textContent);
    button.textContent = button.dataset.copy;
    setTimeout(() => { button.textContent = label; }, 2000);
  });
}
