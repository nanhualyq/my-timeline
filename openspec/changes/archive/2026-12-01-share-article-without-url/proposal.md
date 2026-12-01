## Why

Sharing an entry's article text currently appends the entry's URL as a last
paragraph. That URL is already one menu item away — "Share link" sends the URL
and nothing else — so in the article share it is a duplicate: it makes an
otherwise clean message end in a bare URL, and most targets then render a link
preview of the same article underneath the text the reader chose to send. The
reader who wanted the link would have picked the link share.

## What Changes

- The article-text payload becomes the entry's title, then the article's text,
  and stops there. No URL, no trailing separator.
- An entry whose article renders no text shares its title alone rather than
  title plus URL. The article share is never an empty message, and the link is
  still available as its own share.
- The link payload is unchanged: the URL alone, with the title as the subject.
- Nothing else changes: the two actions, their labels, their order in the pane
  menu, their availability rules (no link share without a link, no share at all
  where the platform has no sharing interface), and the guarantee that sharing
  edits nothing.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `entry-sharing`: the article-text payload no longer carries the entry's URL —
  it is the title and the rendered article text, and a text-less article shares
  its title alone. The requirement's rationale for the URL ("so a recipient can
  open the source") moves to the link share, which is the action that carries
  it.

## Impact

- `src/lib/share.ts` — the article branch of `sharePayload` stops appending
  `source.link`; the doc comment that explains the choice is rewritten.
- `src/__tests__/share.spec.ts` — the article cases assert title-then-text and a
  payload that does not contain the URL; the no-text case expects the title
  alone instead of title and URL.
- `src/__tests__/touchGestures.spec.ts` — the pane-menu case "shares the
  article's text with its title and URL" expects the payload without the URL and
  is renamed accordingly.
- No Rust, no plugin, no schema, no dependency changes: the payload is assembled
  entirely in the frontend, and the native command forwards whatever it is
  handed.
