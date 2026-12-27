## Context

See proposal.md — Why. Two pieces of the current implementation produce the
observed result:

- `translate::is_chinese` divides Han characters by *every* non-whitespace
  character. A gold-price entry (`金价 $3636.99/盎司 (782.3 元/克)` +
  `现货黄金 $3636.99/盎司，24332.55 元/盎司，782.3 元/克。`, measured from the
  reader's own library) comes out at 27.9% Han, and a Chinese article that names
  `Birch and Swinnerton-Dyer`, `GitHub`, `openai/math` comes out at 29.7% —
  both just under the 30% bar, both sent.
- The queue's only path that clears a stored translation lives in `select`,
  which sees only `db::translation_candidates`. A row whose translation was
  fingerprinted with the same text it displays is deliberately *not* a
  candidate (`zh_src_title IS NOT title` is false), so that path can never
  reach it: the no-op translation is permanent, and the reading pane keeps
  drawing `excerpt_zh` and the grey original `excerpt` on top of each other.

## Goals / Non-Goals

**Goals:**

- The language test reflects what makes text need translation (foreign
  language), not how many digits it prints.
- Entries already damaged by the old test — and any future model that copies
  Chinese through unchanged — lose the no-op translation the next time the row
  is loaded, with no user action and no provider request.
- No schema change, no sync change, no new command.

**Non-Goals:**

- Re-deciding eligibility from a stored flag. The spec keeps the text as the
  single source of truth for whether an entry needs translation; this change
  does not introduce a "skipped because Chinese" marker.
- Judging the translation's quality. The retirement rule reads the source text
  only: a translation is dropped because the entry's own text is Chinese, not
  because the translation looks identical or poor.
- Translating the reading pane's article body.

## Decisions

**Count letters, not characters.** `is_chinese` keeps its shape (Han ratio > 30%
wins) but the denominator becomes Han + other letters, using `char::is_alphabetic`
for the non-Han side (Latin, Cyrillic, Greek…), with the Han ranges widened to
include compatibility ideographs. Digits, punctuation, currency symbols, math
signs and emoji contribute to neither side. Kana and hangul keep their veto; a
text with no letters at all stays "not Chinese". Alternative considered:
raising the threshold above the numerals case — rejected, because it does not
separate the cases (a longer price list would need a higher bar each time) and
it would let genuinely English text with a Chinese quote through.

**Retire no-op translations from the loaded rows, in the queue.** `select` gains
a pass over the loaded ids that hold a stored translation (a small sibling query
to `translation_candidates`, since those rows are not candidates) and clears
every one whose current title and excerpt are Chinese, appending
`WrittenTranslation { title_zh: None, excerpt_zh: None }` — the shape the
frontend already merges into rows in place, and the same shape the existing
Chinese-source clear reports. The pass is bounded by the loaded ids like every
other piece of queue work, so an unloaded row keeps its stale translation until
it is scrolled into view, and it makes no provider request. Alternative
considered: hiding a translation in the frontend when `excerpt_zh == excerpt` —
rejected, it leaves the wrong row in the database, cannot tell a copy-through
from a legitimate identical answer, and would have to be repeated in every
place that decides whether to draw the block.

**Clearing is not a "pending" round.** A round whose only work was retiring
translations returns `pending: false` when nothing else is selected, so the
cycle stops instead of spinning.

## Risks / Trade-offs

[The letter-only denominator calls a long English article with a long Chinese
quotation Chinese] → The bar is a share of letters, and English prose outnumbers
a quoted Chinese phrase many times over; the same trade-off already exists in
the 30% rule and errs the same way.

[A model's Chinese paraphrase of a Chinese entry is retired along with the
copy-through kind] → Intended: the entry reads in Chinese either way, and a
stored translation the reader cannot act on is worse than none — it is what
puts the duplicated excerpt in the reading pane.

[The retirement pass runs on every batch over the loaded window] → It is one
indexed lookup by primary key over a bounded id set (the loaded rows), and only
rows with a non-null `title_zh` are inspected.

## Migration Plan

Nothing to migrate by hand: the retirement pass runs on the next batch over the
loaded window, so the affected rows clean themselves up the first time they are
loaded with translation enabled. Replayed against the reader's own `reader.db`
(196 rows holding a translation): exactly 3 read as Chinese under the
letter-only rule — the three whose stored translation is their own title — and
the other 193, all English sources, are untouched.
