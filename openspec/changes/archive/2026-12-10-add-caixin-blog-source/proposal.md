## Why

The reader subscribes to two 财新博客 author blogs through a Next.js route
deployed on Vercel (`https://my-rsshub-dun-one.vercel.app/caixin/blog/<slug>?token=…`),
so an author's posts depend on a second service being up, reachable from this
machine, and holding a token the app must keep sending. The same collection can
be done by this build against 财新's own endpoints — which is how `timeline://caixin/news`
already replaces that deployment's other route — and the app would then collect
the blogs itself, with no third party in the path.

## What Changes

- The built-in `caixin` source gains an open-ended path `blog/<author-slug>`,
  so `timeline://caixin/blog/<slug>` is subscribable, e.g.
  `timeline://caixin/blog/wuxiaobo`.
- Collecting such a subscription reads the author's own blog page for the
  author id the site itself uses, then reads that author's post list from
  财新's blog API — two GET requests, no credential, no third-party host.
- `caixin`'s refusal message states the open-ended path shape
  (`news, blog/<author-slug>`) instead of listing paths only.
- No offer is added to the subscription input: `blog` alone is not a
  subscription, so only `timeline://caixin/news` stays offered.
- The Vercel route stays deployed and is **not** touched by this change; the
  two existing Vercel subscriptions are unsubscribed and re-subscribed by hand,
  deliberately giving up their read state rather than rewriting stored URLs.

## Capabilities

### New Capabilities

<!-- none -->

### Modified Capabilities

- `custom-sources`: adds the requirement that the `caixin` source provides an
  author blog list at `blog/<author-slug>` — how such a path is written and
  canonicalised, how an author is resolved, what identifies and dates an entry,
  and which answers are failures rather than empty collections.

## Impact

- `src-tauri/src/sources/caixin.rs` — the `Source` impl gains the path, the
  `path_help` override, and a second collection path; the existing `news`
  collection is unchanged.
- `src-tauri/src/sources/mod.rs` — no registry change (same source name), tests
  that assert what `caixin` offers or refuses.
- `src-tauri/testdata/` — captured author page and post-list fixtures.
- Reader libraries: two subscriptions are replaced by hand; read and star marks
  recorded under the Vercel URLs are not carried over.
- No change to sync, retention, the Vue side, or `my-rsshub`.
