# Prose linting

[Docs index](README.md)

stopslop also lints `.md`, `.mdx`, `.txt`, `.rst`, and `.html`/`.htm` files:
same binary, same deterministic regex/structural matching, no LLM involved
in the scan.

HTML is parsed with tree-sitter-html, and the rules see what a reader sees:
visible text, HTML comments, and `href`/`src` attribute values. Everything
else is blanked, including `<script>`, `<style>`, `<pre>`, `<code>`,
`<textarea>`, `<template>`, `<svg>`, `<math>`, and `<noscript>` bodies.
Django/Jinja `{{ … }}`, `{% … %}`, and `{# … #}` are blanked before parsing
too. Each leaf block element (`<p>`, `<div>`, `<blockquote>`, `<td>`) is one
paragraph for the rhythm, recap, synonym, and uniformity rules; list items,
headings, table cells, and form controls never are, and a `<footer>` is
never the ending. `<strong>`/`<b>` count as
bold, inline `<code>` counts as words, and `&mdash;`, `&#8212;`, and the
curly-quote entities are read as the characters they encode. `&ndash;` and
every other entity stay blank.

SLOP011–013 catch mechanical, high-confidence artifacts (leftover chat-turn
phrasing including reasoning-chain scaffolding and acknowledgment loops,
citation-tool tokens, unfilled placeholders) and are Tier A: a finding there
fails the run. SLOP001 (elision comments) also runs on HTML, reading
`<!-- ... -->` the way it reads a code comment on every other lang, and
defers to SLOP013 on a comment the two would otherwise both flag. SLOP014,
SLOP018, and the formulaic-shape rules SLOP022–025 and SLOP029 are on by
default too but Tier B, warn-only: judgment calls the tool still surfaces
every run, just without the power to fail CI. SLOP018
flags every mid-prose dash outright (the one exemption is a block-opening
attribution dash like `— Oscar Wilde`).

The rest are document-wide density and style rules, also on by default: hedging,
overused vocabulary, rhetorical parallelism, boldface overuse,
heading formatting, promotional register, hyphen stacking, sentence length,
synonym rotation, outline filler, change-narrating docs, colon reveals,
filler and adverb density, weak-verb phrasing, dramatic fragmentation, and
mechanical uniformity. SLOP041 requires both low variation in sentence length
and frequent repetition of three-word sequences in a document of at least
200 words. These are judgment calls rather than
mechanical certainties, so they're warn-only. Silence the ones you don't want
by code (`--ignore SLOP015`) or by group (`--ignore verbosity`). Expect some
noise from them: a finding here is a lead to investigate rather than a
verdict. As with the rest of stopslop, this is a writing-quality
gate, not a claim about who or what wrote the text: every rule flags a
concrete pattern (a stale phrase, an unfilled slot, a density threshold,
a document-level statistic), never "this is AI-generated."

Two English statistics are opt-in with `--extend-select SLOP058,SLOP059`.
SLOP058 counts *for*, *and*, *nor*, *but*, *or*, *yet* and *so* per paragraph.
SLOP059 looks for explicit clause markers such as *because* or *which* in
statements ending in a period. At least half the statements must contain
common English words. The rule misses clauses that omit the marker.
It also counts "that" when it points to a noun, as in "that train".
Both skip Markdown block quotes, but not `<blockquote>` text in HTML.

Every enabled rule runs every natural-language panel it declares, on every document,
by default: nothing to configure, nothing to detect. `Lang` is the file
syntax (Markdown, MDX, ...); `NatLang` is a separate axis for which
lexicons a rule's phrase panels actually cover, listed per rule in the `NL`
column of the [rule table](rules.md). Rules that measure structure or punctuation without a lexicon
already run on pt-BR text. Phrase-panel rules
gain a pt-BR panel one rule at a time, each proven by a fixture under
`tests/fixtures/markdown/pt-br/` before the rule may list `pt-BR`.
SLOP016 counts English and Brazilian Portuguese vocabulary separately. A
document must reach both the density and distinct-word thresholds in one
language. The pt-BR panel requires at least 150 words, three distinct
word forms and seven occurrences per 1,000 words. Each occurrence counts once.
We selected words whose share of Brazilian-affiliated Portuguese abstracts
in 2024 exceeded the trend projected from 2021 and 2022, then calibrated
the thresholds on [DiplomatrixBR essays](https://huggingface.co/datasets/melll-uff/diplomatrixbr-gen).

SLOP014 (cliché phrases), SLOP032 (hyphenated-compound
overuse), SLOP058 and SLOP059 remain English-only, and
[issue #30](https://github.com/mgiovani/stopslop/issues/30) tracks the rest.
`pt` and `pt-PT` both resolve to the same Brazilian lexicon as `pt-BR`, a
best-effort alias rather than a separate European-Portuguese panel. An HTML
page that declares `<html lang="...">` narrows its own run to that language
when the config allows it (`.rst` docinfo and Markdown front matter carry no
such hint yet). SLOP033's overlong-sentence cap rises to 57 words once a run
is Portuguese-only (`language = "pt-BR"`, measured against English's 50 on
matched corpora). SLOP041 uses the same thresholds in both languages.
SLOP029 keeps its recap
word cap for Portuguese, where student essays close this way, and drops it for
an English opener followed by a comma. SLOP043 and SLOP029's kicker cap are
still unmeasured for Portuguese, and `language = "pt-BR"` in
`stopslop.toml` restricts a run to the Portuguese panels only.

