import { describe, expect, it, vi } from "vitest";
import {
  createRefreshRunner,
  DEFAULT_CONCURRENCY,
  dueAt,
  dueTargets,
  DUE_JITTER_MS,
  hostOf,
  HOST_GAP_MS,
  interleaveByHost,
  isDue,
  jitterFor,
  jitterWindowMs,
  nextDueAt,
  type FeedResult,
  type RefreshTarget,
} from "../lib/refresh";
import type { FeedRefresh } from "../api";

function target(
  feedId: number,
  url: string,
  lastFetchedAt: string | null = null,
  minIntervalMinutes = 30,
): RefreshTarget {
  return { feedId, url, lastFetchedAt, minIntervalMinutes };
}

function ok(feedId: number, newEntries = 0): FeedRefresh {
  return { feed_id: feedId, error: null, new_entries: newEntries, http_status: null };
}

function refused(feedId: number, status = 429): FeedRefresh {
  return {
    feed_id: feedId,
    error: `HTTP ${status} Too Many Requests`,
    new_entries: 0,
    http_status: status,
  };
}

function failed(feedId: number, message = "offline"): FeedRefresh {
  return { feed_id: feedId, error: message, new_entries: 0, http_status: null };
}

/** Collects what the runner reports, and lets a test wait for the summary. */
function harness(options: {
  refreshFeed: (feedId: number) => Promise<FeedRefresh>;
  concurrency?: number;
  now?: () => number;
  sleep?: (ms: number) => Promise<void>;
}) {
  const results: FeedResult[] = [];
  const onRunStart = vi.fn();
  const onSettled = vi.fn();
  let settle!: () => void;
  const done = new Promise<void>((resolve) => (settle = resolve));
  const runner = createRefreshRunner({
    refreshFeed: options.refreshFeed,
    concurrency: () => options.concurrency ?? DEFAULT_CONCURRENCY,
    now: options.now,
    sleep: options.sleep ?? (async () => {}),
    onRunStart,
    onFeedResult: (result) => results.push(result),
    onSettled: () => {
      onSettled();
      settle();
    },
  });
  return { runner, results, onRunStart, onSettled, done };
}

describe("host grouping", () => {
  it("groups by hostname and leaves unparseable urls on their own", () => {
    expect(hostOf("https://Blog.Example.com/feed")).toBe("blog.example.com");
    expect(hostOf("not a url")).toBe("not a url");
  });

  it("interleaves so consecutive dispatches come from different hosts", () => {
    const ordered = interleaveByHost([
      target(1, "https://a.example/1"),
      target(2, "https://a.example/2"),
      target(3, "https://a.example/3"),
      target(4, "https://b.example/1"),
      target(5, "https://c.example/1"),
    ]);

    expect(ordered.map((t) => t.feedId)).toEqual([1, 4, 5, 2, 3]);
  });
});

describe("due eligibility", () => {
  const now = Date.parse("2026-05-01T12:00:00Z");

  it("fetches a feed that was never fetched", () => {
    expect(isDue(target(1, "https://a.example/1"), now)).toBe(true);
  });

  it("skips a feed fetched inside the interval", () => {
    const fetched = new Date(now - 2 * 60_000).toISOString();
    expect(isDue(target(1, "https://a.example/1", fetched), now)).toBe(false);
  });

  it("fetches a feed older than the interval", () => {
    const fetched = new Date(now - 40 * 60_000).toISOString();
    expect(isDue(target(1, "https://a.example/1", fetched), now)).toBe(true);
  });

  it("never schedules a feed before its jittered offset has passed", () => {
    const feedId = 7;
    const jitter = jitterFor(feedId, 30);
    const justInside = new Date(now - (30 * 60_000 + jitter) + 1000).toISOString();
    const justOutside = new Date(now - (30 * 60_000 + jitter) - 1000).toISOString();

    expect(isDue(target(feedId, "https://a.example/7", justInside), now)).toBe(false);
    expect(isDue(target(feedId, "https://a.example/7", justOutside), now)).toBe(true);
  });

  /// The spread exists to separate feeds, not to lengthen a short interval: a
  /// fixed minute of it would make "every minute" mean "every two".
  it("keeps the spread inside the interval it belongs to", () => {
    const minute = jitterWindowMs(1);
    expect(minute).toBe(15_000);
    expect(jitterWindowMs(4)).toBe(DUE_JITTER_MS);
    expect(jitterWindowMs(1440)).toBe(DUE_JITTER_MS);
    expect(jitterWindowMs(0)).toBe(0);

    for (const feedId of [1, 2, 3, 7, 42, 1001]) {
      expect(jitterFor(feedId, 1)).toBeLessThan(15_000);
      expect(jitterFor(feedId, 1440)).toBeLessThan(DUE_JITTER_MS);
    }

    // Still derived from the id, so two feeds keep different due times.
    expect(jitterFor(1, 30)).not.toBe(jitterFor(2, 30));
  });

  it("leaves a one-minute feed due about a minute after its fetch", () => {
    const feedId = 3;
    const spread = jitterFor(feedId, 1);
    expect(spread).toBeLessThan(15_000);

    const at = new Date(now - (60_000 + spread)).toISOString();
    const short = new Date(now - (60_000 + spread) + 1).toISOString();

    expect(isDue(target(feedId, "https://a.example/3", at, 1), now)).toBe(true);
    expect(isDue(target(feedId, "https://a.example/3", short, 1), now)).toBe(false);
    expect(dueAt(target(feedId, "https://a.example/3", at, 1))).toBe(now);
  });

  it("keeps only the eligible targets, in their original order", () => {
    const fresh = new Date(now - 60_000).toISOString();
    const old = new Date(now - 24 * 60 * 60_000).toISOString();
    const targets = [
      target(1, "https://a.example/1", old),
      target(2, "https://b.example/1", fresh),
      target(3, "https://c.example/1", null),
    ];

    expect(dueTargets(targets, now).map((t) => t.feedId)).toEqual([1, 3]);
  });

  it("is due exactly at its own interval and a minute short of it", () => {
    const feedId = 1;
    const at = new Date(now - (30 * 60_000 + jitterFor(feedId, 30))).toISOString();
    const short = new Date(
      now - (30 * 60_000 + jitterFor(feedId, 30)) + 60_000,
    ).toISOString();

    expect(isDue(target(feedId, "https://a.example/1", at), now)).toBe(true);
    expect(isDue(target(feedId, "https://a.example/1", short), now)).toBe(false);
  });

  /// Two subscriptions in one library are fetched on different rhythms, so the
  /// age of a fetch means nothing without the interval it is measured against.
  it("measures each feed against its own interval", () => {
    const fetched = new Date(now - 90 * 60_000).toISOString();
    const url = "https://a.example/1";

    expect(isDue(target(1, url, fetched, 30), now)).toBe(true);
    expect(isDue(target(1, url, fetched, 180), now)).toBe(false);
  });

  it("says when the earliest of them becomes due", () => {
    const soon = new Date(now - 10 * 60_000).toISOString();
    const later = new Date(now - 60_000).toISOString();
    const targets = [
      target(1, "https://a.example/1", soon, 60),
      target(2, "https://b.example/1", later, 1440),
    ];

    const at = nextDueAt(targets, now);
    expect(at).not.toBeNull();
    expect(at! - now).toBeGreaterThan(49 * 60_000);
    expect(at! - now).toBeLessThanOrEqual(51 * 60_000);
  });

  it("reports nothing due when one of them already is", () => {
    const targets = [
      target(1, "https://a.example/1", new Date(now - 60_000).toISOString(), 60),
      target(2, "https://b.example/1", null, 60),
    ];

    expect(nextDueAt(targets, now)).toBeNull();
  });
});

describe("a run", () => {
  it("reports each feed as it lands and settles once", async () => {
    const { runner, results, onRunStart, onSettled, done } = harness({
      refreshFeed: async (feedId) => ok(feedId, feedId === 1 ? 3 : 0),
    });

    runner.start([target(1, "https://a.example/1"), target(2, "https://b.example/1")]);
    await done;

    expect(onRunStart).toHaveBeenCalledTimes(1);
    expect(onSettled).toHaveBeenCalledTimes(1);
    expect(results).toHaveLength(2);
    expect(results.map((r) => r.feedId).sort()).toEqual([1, 2]);
    expect(results.find((r) => r.feedId === 1)).toEqual({
      feedId: 1,
      ok: true,
      newEntries: 3,
      error: null,
      status: null,
    });
    expect(results.find((r) => r.feedId === 2)?.newEntries).toBe(0);
  });

  it("reports a failed feed without failing the run", async () => {
    const { runner, results, done } = harness({
      refreshFeed: async (feedId) => (feedId === 2 ? failed(feedId) : ok(feedId)),
    });

    runner.start([target(1, "https://a.example/1"), target(2, "https://b.example/1")]);
    await done;

    expect(results).toHaveLength(2);
    const bad = results.find((r) => r.feedId === 2);
    expect(bad?.ok).toBe(false);
    expect(bad?.error).toBe("offline");
  });

  it("treats a command that throws as a failed feed", async () => {
    const { runner, results, done } = harness({
      refreshFeed: async () => {
        throw new Error("bridge is gone");
      },
    });

    runner.start([target(1, "https://a.example/1")]);
    await done;

    expect(results).toHaveLength(1);
    expect(results[0].ok).toBe(false);
    expect(results[0].error).toContain("bridge is gone");
  });

  it("reports an empty target list as an empty run", async () => {
    const { runner, results, onRunStart, onSettled, done } = harness({
      refreshFeed: async (feedId) => ok(feedId),
    });
    runner.start([]);
    await done;

    expect(results).toHaveLength(0);
    expect(onRunStart).toHaveBeenCalledTimes(1);
    expect(onSettled).toHaveBeenCalledTimes(1);
  });
});

describe("concurrency", () => {
  it("never has two requests in flight to the same host", async () => {
    let inFlight = new Map<string, number>();
    let overlapped = false;
    const { runner, done } = harness({
      refreshFeed: async (feedId) => {
        const host = `h${feedId % 2}`;
        const now = (inFlight.get(host) ?? 0) + 1;
        inFlight.set(host, now);
        if (now > 1) overlapped = true;
        await new Promise((resolve) => setTimeout(resolve, 1));
        inFlight.set(host, (inFlight.get(host) ?? 1) - 1);
        return ok(feedId);
      },
    });

    runner.start([
      target(1, "https://one.example/1"),
      target(2, "https://one.example/2"),
      target(3, "https://one.example/3"),
      target(4, "https://one.example/4"),
    ]);
    await done;

    expect(overlapped).toBe(false);
  });

  it("starts feeds on other hosts while one host works through its queue", async () => {
    const started: number[] = [];
    const { runner, done } = harness({
      concurrency: 2,
      refreshFeed: async (feedId) => {
        started.push(feedId);
        await new Promise((resolve) => setTimeout(resolve, 1));
        return ok(feedId);
      },
    });

    runner.start([
      target(1, "https://one.example/1"),
      target(2, "https://one.example/2"),
      target(3, "https://two.example/1"),
    ]);
    await done;

    // Interleaved, so the second host starts before the first host's queue is
    // drained: `started` reads 1, 3, 2 rather than 1, 2, 3.
    expect(started).toEqual([1, 3, 2]);
  });

  it("respects the overall limit", async () => {
    let inFlight = 0;
    let peak = 0;
    const { runner, done } = harness({
      concurrency: 2,
      refreshFeed: async (feedId) => {
        inFlight += 1;
        peak = Math.max(peak, inFlight);
        await new Promise((resolve) => setTimeout(resolve, 1));
        inFlight -= 1;
        return ok(feedId);
      },
    });

    runner.start(
      Array.from({ length: 6 }, (_, i) =>
        target(i + 1, `https://h${i + 1}.example/feed`),
      ),
    );
    await done;

    expect(peak).toBe(2);
  });

  it("leaves the configured gap between two requests to one host", async () => {
    const slept: number[] = [];
    let clock = 0;
    const { runner, done } = harness({
      now: () => clock,
      sleep: async (ms) => {
        slept.push(ms);
        clock += ms;
      },
      refreshFeed: async (feedId) => {
        clock += 5;
        return ok(feedId);
      },
    });

    runner.start([
      target(1, "https://one.example/1"),
      target(2, "https://one.example/2"),
      target(3, "https://one.example/3"),
    ]);
    await done;

    expect(slept).toEqual([300, 300]);
  });
});

describe("a refusal", () => {
  it("fails the feed on the first attempt, without waiting or retrying", async () => {
    let clock = 0;
    let attempts = 0;
    const slept: number[] = [];
    const { runner, results, done } = harness({
      now: () => clock,
      sleep: async (ms) => {
        slept.push(ms);
        clock += ms;
      },
      refreshFeed: async (feedId) => {
        attempts += 1;
        return refused(feedId);
      },
    });

    runner.start([target(1, "https://one.example/1")]);
    await done;

    expect(attempts, "the run does not dispatch it again").toBe(1);
    expect(slept, "the run does not wait on the host").toEqual([]);
    expect(results).toHaveLength(1);
    expect(results[0].ok).toBe(false);
    expect(results[0].status).toBe(429);
  });

  it("does not hold the host's other feeds, which keep their spacing", async () => {
    let clock = 0;
    const slept: number[] = [];
    const { runner, results, done } = harness({
      now: () => clock,
      sleep: async (ms) => {
        slept.push(ms);
        clock += ms;
      },
      refreshFeed: async (feedId) => {
        clock += 5;
        return feedId === 1 ? refused(1) : ok(feedId);
      },
    });

    runner.start([
      target(1, "https://one.example/1"),
      target(2, "https://two.example/1"),
      target(3, "https://one.example/2"),
    ]);
    await done;

    // The refused feed is one failure, its host's next feed still runs, and
    // the gap between that host's two requests is the ordinary one.
    expect(slept).toEqual([HOST_GAP_MS]);
    expect(results).toHaveLength(3);
    expect(results.filter((result) => !result.ok)).toHaveLength(1);
    expect(results.find((result) => result.feedId === 1)?.status).toBe(429);
  });

  it("reports every attempt as it lands", async () => {
    let clock = 0;
    const { runner, results, done } = harness({
      now: () => clock,
      sleep: async (ms) => {
        clock += ms;
      },
      refreshFeed: async (feedId) => refused(feedId),
    });

    runner.start([target(1, "https://one.example/1"), target(2, "https://one.example/2")]);
    await done;

    expect(results).toHaveLength(2);
    expect(results.every((result) => !result.ok && result.status === 429)).toBe(true);
  });
});

describe("single flight", () => {
  it("does not dispatch a feed twice when triggered again", async () => {
    const calls: number[] = [];
    const { runner, onRunStart, done } = harness({
      refreshFeed: async (feedId) => {
        calls.push(feedId);
        await new Promise((resolve) => setTimeout(resolve, 1));
        return ok(feedId);
      },
    });

    const targets = [target(1, "https://a.example/1"), target(2, "https://b.example/1")];
    runner.start(targets);
    runner.start(targets);
    await done;

    expect(calls.sort()).toEqual([1, 2]);
    expect(onRunStart, "extending a live run is not a new run").toHaveBeenCalledTimes(1);
  });

  it("adds feeds a narrow trigger asked for while the run is in flight", async () => {
    const seen: number[] = [];
    let release!: () => void;
    const gate = new Promise<void>((resolve) => (release = resolve));
    const { runner, results, done } = harness({
      refreshFeed: async (feedId) => {
        seen.push(feedId);
        if (feedId === 1) await gate;
        return ok(feedId);
      },
    });

    runner.start([target(1, "https://a.example/1")]);
    await new Promise((resolve) => setTimeout(resolve, 0));
    runner.start([
      target(1, "https://a.example/1"),
      target(2, "https://b.example/1"),
      target(3, "https://c.example/1"),
    ]);
    release();
    await done;

    expect(seen.sort()).toEqual([1, 2, 3]);
    expect(results).toHaveLength(3);
  });

  it("reports itself as running until the run settles", async () => {
    const { runner, done } = harness({
      refreshFeed: async (feedId) => {
        await new Promise((resolve) => setTimeout(resolve, 1));
        return ok(feedId);
      },
    });

    expect(runner.isRunning()).toBe(false);
    runner.start([target(1, "https://a.example/1")]);
    expect(runner.isRunning()).toBe(true);
    await done;
    expect(runner.isRunning()).toBe(false);
  });
});

describe("run boundaries", () => {
  it("announces a fresh run once per run, not per trigger", async () => {
    const gates: Array<() => void> = [];
    const { runner, onRunStart, onSettled } = harness({
      refreshFeed: async (feedId) => {
        await new Promise<void>((resolve) => gates.push(resolve));
        return ok(feedId);
      },
    });

    runner.start([target(1, "https://a.example/1")]);
    runner.start([target(1, "https://a.example/1"), target(2, "https://b.example/1")]);
    expect(onRunStart).toHaveBeenCalledTimes(1);
    while (gates.length > 0 || runner.isRunning()) {
      gates.splice(0).forEach((release) => release());
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    expect(onSettled).toHaveBeenCalledTimes(1);

    runner.start([target(1, "https://a.example/1")]);
    while (gates.length > 0 || runner.isRunning()) {
      gates.splice(0).forEach((release) => release());
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    expect(onRunStart, "a second run is a fresh run").toHaveBeenCalledTimes(2);
    expect(onSettled).toHaveBeenCalledTimes(2);
  });

  it("calls back nothing after a run has settled", async () => {
    const onFeedResult = vi.fn();
    const onSettled = vi.fn();
    const runner = createRefreshRunner({
      refreshFeed: async (feedId) => ok(feedId),
      onFeedResult,
      onSettled,
    });

    runner.start([target(1, "https://a.example/1")]);
    await new Promise((resolve) => setTimeout(resolve, 5));

    expect(onFeedResult).toHaveBeenCalledTimes(1);
    expect(onSettled).toHaveBeenCalledTimes(1);
  });
});

describe("a host that refuses every feed", () => {
  it("fails them all on one attempt each, and ends the run", async () => {
    let clock = 0;
    let attempts = 0;
    const { runner, results, done } = harness({
      now: () => clock,
      sleep: async (ms) => {
        clock += ms;
      },
      refreshFeed: async (feedId) => {
        attempts += 1;
        return refused(feedId);
      },
    });

    runner.start([
      target(1, "https://one.example/1"),
      target(2, "https://one.example/2"),
      target(3, "https://one.example/3"),
    ]);
    await done;

    expect(attempts, "one attempt per feed, no retries").toBe(3);
    expect(results).toHaveLength(3);
    expect(results.every((result) => !result.ok && result.status === 429)).toBe(true);
  });
});
