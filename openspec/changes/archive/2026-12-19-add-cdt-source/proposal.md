# Add CDT (中国数字时代) as a built-in source

## Why

The reader wants 中国数字时代's feed (`https://chinadigitaltimes.net/chinese/feed`)
subscribed as `timeline://cdt/news`, and the publisher's article bodies open with
a block that is not article text. Measured on the feed captured on 2026-12-18
(158,732 bytes, 7 items): 5 of the 7 `content:encoded` bodies begin with

```html
<div style="width:42%;float:right;padding-left:20px;">
  <div class="su-spoiler …"><div class="su-spoiler-title">…CDT 档案卡</div>
  <div class="su-spoiler-content">
    <strong>标题：</strong>… <strong>作者：</strong>… <strong>发表日期：</strong>…
    <strong>来源：</strong>… <strong>主题归类：</strong>… <strong>CDS收藏：</strong>…
    <strong>版权说明：</strong>该作品版权归原作者所有。中国数字时代仅对原作进行存档…
  </div></div>
</div>
```

— a floating 42%-wide metadata card (`CDT 档案卡`) that duplicates the entry's own
title, states CDT's copyright note, and sits above the article in the reading
pane. The two items that carry no card are one-image and one-quote posts.

Subscribing to the plain feed URL would render that card in every article, so the
feed needs collecting with a rule that removes it — which is what a built-in
source is for.

## What Changes

- A new built-in source `cdt` offering the path `news`, addressable as
  `timeline://cdt/news`, collecting the publisher's RSS feed
  `https://chinadigitaltimes.net/chinese/feed`.
- One collection is one request: the feed and nothing else. The articles
  themselves are not fetched.
- Every entry's stored body is the feed's content with the `CDT 档案卡` block
  removed — the block the publisher wraps in its spoiler shortcode, identified by
  the card's own title text, together with any wrapper that is left holding
  nothing else. A body carrying no such block is stored as published. The block's
  contents are not relocated, summarised, or kept anywhere else: 作者 / 发表日期 /
  来源 / 主题归类 / CDS收藏 / 版权说明 are dropped with it.
- The rule runs on the publisher's own markup, before the shared ingest rules
  derive the row's snippet and cover from the content, so an item's snippet opens
  with the article rather than with `标题：…`. Measured: 6 of 7 items carry a
  `<description>` that no card ever appears in, and one item carries none — its
  snippet is the case the ordering decides.
- Entries keep the publisher's own identity, link, and time: the WordPress GUID
  (`https://chinadigitaltimes.net/chinese/?p=735147`), the article address
  (`https://chinadigitaltimes.net/chinese/735147.html`), and the feed's `pubDate`
  — the card's `发表日期` is CDT's repost time's counterpart and is removed with
  the card, deliberately.
- The source appears among the add-feed input's autocomplete candidates through
  the existing suggestion mechanism, with no change to the input itself.
- The source appears by name in the error that refuses an unknown source.
- Reader-visible consequence: subscribing to the plain feed URL keeps rendering
  the card, as it does today; the card-free reading is what `timeline://cdt/news`
  provides.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `custom-sources`: CDT's feed is added as a provided source, with the one path
  it offers, the identity and link its entries carry, and the rule that the
  `CDT 档案卡` block is removed from the stored body before the shared rules
  derive the row's snippet and cover from it — including that a body without the
  block is stored unchanged and that a card whose title the publisher has
  reworded stops being recognised rather than being guessed at.

## Impact

- `src-tauri/src/sources/cdt.rs` (new): the collection and the archive-card
  removal rule.
- `src-tauri/src/sources/mod.rs`: register the source (one static, one line in
  the source list) and add its name to the test that states every source this
  build provides.
- `src-tauri/src/fetch.rs`: `parse_feed` gains a variant that lets a source
  rewrite an entry's content and summary before `finish_entry` derives the
  snippet, the cover and the sanitised body from them; `parse_feed` itself stays
  the identity transform, so no existing caller changes behaviour.
- `src-tauri/testdata/cdt-feed.xml` (new): the captured feed trimmed to the
  items that prove the rule, as the other captures are.
- `openspec/specs/custom-sources/spec.md`: the requirement added above, through
  this change's delta.
- Frontend (`src/`): no change. The suggestion list, the refresh summary and the
  reading pane are driven by the registry and the stored body this change writes.
- `my-rsshub`: no change. Nothing in this repository reads CDT today.
