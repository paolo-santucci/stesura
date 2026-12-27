-- Structure writer for the Pandoc conformance test (markdown/pandoc_oracle.rs).
--
-- Usage: pandoc -f markdown -t structure.lua
--
-- Prints one line per top-level block. A paragraph is `Para[<inlines>]`, any
-- other block is its Pandoc tag alone (`BulletList`, `CodeBlock`, ...).
-- Inlines are tokens joined by one space: a word is its text, a run of
-- spaces is `Space`, a formatted run is `Tag[<inlines>]`, a note is `Note[<inlines>]` and a span is
-- `Span(#id .class key=value)[<inlines>]` (the parentheses are omitted when the
-- span has no attributes). Pandoc's `Underline` is written as
-- `Span(.underline)`, the notation of the source `[x]{.underline}`.
--
-- Pandoc's `smart` extension turns quotes, dashes and ellipses into typographic
-- glyphs. They are not markup, so the writer folds them back to the ASCII
-- characters and the Rust side folds the model text the same way. `Quoted`
-- becomes the quote characters around its content, glued to the neighbouring
-- words.

local fold_pairs = {
  { "\u{2019}", "'" },
  { "\u{2018}", "'" },
  { "\u{201C}", '"' },
  { "\u{201D}", '"' },
  { "\u{2014}", "---" },
  { "\u{2013}", "--" },
  { "\u{2026}", "..." },
}

local function fold(text)
  for _, pair in ipairs(fold_pairs) do
    text = text:gsub(pair[1], pair[2])
  end
  return text
end

local function attributes(attr)
  local parts = {}
  if attr.identifier ~= "" then
    parts[#parts + 1] = "#" .. attr.identifier
  end
  for _, class in ipairs(attr.classes) do
    parts[#parts + 1] = "." .. class
  end
  for _, pair in ipairs(attr.attributes) do
    parts[#parts + 1] = pair[1] .. "=" .. pair[2]
  end
  if #parts == 0 then
    return ""
  end
  return "(" .. table.concat(parts, " ") .. ")"
end

local render_inlines

-- Appends the tokens of `inlines` to `tokens`. `state.word` collects text that
-- is glued together (words and quote characters) until a token boundary.
local function append_tokens(inlines, tokens, state)
  local function flush()
    if state.word ~= "" then
      tokens[#tokens + 1] = state.word
      state.word = ""
    end
  end
  for _, inline in ipairs(inlines) do
    local tag = inline.tag
    if tag == "Str" then
      state.word = state.word .. fold(inline.text)
    elseif tag == "Space" then
      flush()
      tokens[#tokens + 1] = "Space"
    elseif tag == "Quoted" then
      local quote = inline.quotetype == "DoubleQuote" and '"' or "'"
      state.word = state.word .. quote
      append_tokens(inline.content, tokens, state)
      state.word = state.word .. quote
    elseif tag == "Underline" then
      flush()
      tokens[#tokens + 1] = "Span(.underline)[" .. render_inlines(inline.content) .. "]"
    elseif tag == "Span" then
      flush()
      tokens[#tokens + 1] = "Span" .. attributes(inline.attr) .. "[" .. render_inlines(inline.content) .. "]"
    elseif tag == "Note" then
      flush()
      -- The words of an inline note are one paragraph, or none.
      local words = inline.content[1]
      tokens[#tokens + 1] = "Note[" .. (words and render_inlines(words.content) or "") .. "]"
    elseif inline.content ~= nil then
      flush()
      tokens[#tokens + 1] = tag .. "[" .. render_inlines(inline.content) .. "]"
    else
      flush()
      tokens[#tokens + 1] = tag
    end
  end
end

function render_inlines(inlines)
  local tokens = {}
  local state = { word = "" }
  append_tokens(inlines, tokens, state)
  if state.word ~= "" then
    tokens[#tokens + 1] = state.word
  end
  return table.concat(tokens, " ")
end

function Writer(doc)
  local lines = {}
  for _, block in ipairs(doc.blocks) do
    if block.tag == "Para" then
      lines[#lines + 1] = "Para[" .. render_inlines(block.content) .. "]"
    else
      lines[#lines + 1] = block.tag
    end
  end
  return table.concat(lines, "\n") .. "\n"
end
