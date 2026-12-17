#!/usr/bin/env python3
"""Standalone Pango runtime probe, not a GTK or Rust implementation test."""
import ctypes as c
import json
import time

pango = c.CDLL('libpango-1.0.so.0')
cairo = c.CDLL('libpangocairo-1.0.so.0')
gobject = c.CDLL('libgobject-2.0.so.0')


def bind(lib, name, result, *args):
    fn = getattr(lib, name)
    fn.restype = result
    fn.argtypes = args
    return fn


ptr = c.c_void_p
integer = c.c_int
string = c.c_char_p
font_map = bind(cairo, 'pango_cairo_font_map_get_default', ptr)()
context = bind(pango, 'pango_font_map_create_context', ptr, ptr)(font_map)
layout = bind(pango, 'pango_layout_new', ptr, ptr)(context)
font = bind(pango, 'pango_font_description_from_string', ptr, string)(b'Serif')
bind(pango, 'pango_font_description_set_absolute_size', None, ptr, c.c_double)(font, 18 * 1024)
bind(pango, 'pango_layout_set_font_description', None, ptr, ptr)(layout, font)
bind(pango, 'pango_layout_set_width', None, ptr, integer)(layout, 592 * 1024)
bind(pango, 'pango_layout_set_wrap', None, ptr, integer)(layout, 2)
set_text = bind(pango, 'pango_layout_set_text', None, ptr, string, integer)
get_size = bind(pango, 'pango_layout_get_pixel_size', None, ptr, c.POINTER(integer), c.POINTER(integer))
version = bind(pango, 'pango_version_string', string)().decode()


def measure(text):
    set_text(layout, (text or ' ').encode(), -1)
    width, height = integer(), integer()
    get_size(layout, c.byref(width), c.byref(height))
    assert height.value > 0
    return height.value + 8


def layout_pass(paragraphs, cache):
    start = time.perf_counter()
    heights, next_cache = [], {}
    misses = 0
    for paragraph in paragraphs:
        if paragraph in next_cache:
            height = next_cache[paragraph]
        elif paragraph in cache:
            height = cache[paragraph]
        else:
            height = measure(paragraph)
            misses += 1
        next_cache[paragraph] = height
        heights.append(height)
    return heights, next_cache, misses, round((time.perf_counter() - start) * 1000, 2)


def pages(heights):
    used, count = 0, 1
    for height in heights:
        if used and used + height > 680:
            count += 1
            used = 0
        used += height
    return count


passage = "Elisa arrivò al ponte prima dell'alba. Il fiume era gonfio, e sulle rive gli alberi avevano ancora il colore della notte. Si fermò per ascoltare. Non c'era nessuno, eppure ogni cosa sembrava aspettare il suo ritorno. «Sono qui», disse piano. Poi riprese a camminare, senza sapere che cosa avrebbe trovato dall'altra parte."
paragraphs = []
words = 0
while words < 150_000:
    paragraph = f'{len(paragraphs) // 2 + 1}. {passage}'
    words += len(paragraph.split())
    paragraphs.extend((paragraph, ''))
paragraphs.append('')
try:
    first, cache, cold_misses, cold_ms = layout_pass(paragraphs, {})
    repeat, _, warm_misses, warm_ms = layout_pass(paragraphs, cache)
    assert first == repeat and warm_misses == 0
    edited = list(paragraphs)
    index = (len(edited) // 4) * 2
    edited[index] += ' È una prova. 🌱' * 40
    changed, _, edit_misses, edit_ms = layout_pass(edited, cache)
    assert edit_misses == 1 and changed[index] > first[index]
    full, _, _, full_ms = layout_pass(edited, {})
    assert changed == full
    assert pages(changed) == pages(full)
    print(json.dumps({
        'pango': version, 'words': words, 'paragraphs_including_blanks': len(paragraphs),
        'width_px': 592, 'font_px': 18, 'cold_misses': cold_misses, 'warm_misses': warm_misses,
        'edit_misses': edit_misses, 'cold_ms': cold_ms, 'warm_ms': warm_ms,
        'edit_ms': edit_ms, 'full_after_edit_ms': full_ms,
        'reference_pages_before': pages(first), 'reference_pages_after': pages(changed),
        'cached_vs_full': 'PASS', 'unicode_edit': 'PASS'
    }, indent=2))
finally:
    bind(pango, 'pango_font_description_free', None, ptr)(font)
    unref = bind(gobject, 'g_object_unref', None, ptr)
    unref(layout)
    unref(context)
