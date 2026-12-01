## Context

The article share was specified as "title, text, URL last, so a recipient can
open the source". In practice that sentence costs more than it buys:

- **The URL is already its own share.** The pane menu offers "Share link", which
  sends the URL with nothing else. A reader who wants the URL in the message has
  that action; a reader who picked "Share article text" asked for the text.
- **It ends a message on a bare URL.** Link-previewing targets (messaging apps,
  mail clients) then attach a card for the same article under the text, so the
  reader who wanted a clean quote gets a long message plus a preview.
- **The title already identifies the article.** The URL was justified as "so a
  recipient can open the source", but the recipient of an article share is
  reading a forwarded excerpt, not following a citation; the sender who wants
  the recipient to open the article sends the link share.

## Decision

`sharePayload("article", …)` is the title, then the rendered text, joined by the
same double newline as before — and nothing else. The `link` field of
`ShareSource` is now read only by the link branch.

## The text-less article

With the URL gone, the previous fallback ("title and URL, never an empty
message") has nothing left to fall back to. The payload becomes the title alone.

Considered and rejected:

- **Keep the URL when there is no text.** This is the one case where the URL is
  the only content a recipient can act on — an article that renders no text
  shares a URL and a title, which is close to the link share with a title. It was
  rejected because it makes the payload shape conditional on the article (the
  same reason one menu item exists "clean" and the other exists at all), and
  because title plus URL is exactly what "Share link" already offers. A reader
  looking at an article with no readable text has the link share one row above.
- **Withhold the article share when there is no text.** That removes an action
  from the menu the reader already sees for text-bearing entries, and the spec's
  rule — no action that cannot be honoured — does not apply: a title alone is a
  shareable message. The payload is not empty, so the rule holds as written.

## Availability is untouched

Nothing about which actions appear changes: the article share is still offered
for every entry, and the link share still requires a link. The change is confined
to what the article payload says.

## Consequences

- A recipient of an article share cannot open the source from that message. That
  is the trade the change asks for: the action is a text share, and there is a
  separate action for the URL.
- `ShareSource.link` stays nullable and stays on the type — the link branch and
  the menu's availability rule both still need it.
- No Rust change. The Android plugin forwards `EXTRA_TEXT` verbatim, so the
  shorter payload needs no rebuild of the plugin, and the device behavior of the
  share sheet is unchanged.
