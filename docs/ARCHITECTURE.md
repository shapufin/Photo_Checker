
# Architecture, in one page

The authoritative document is **Build Spec.md**. This page is the map, not the territory.

```
                 ┌──────────── pd-cli ────────────┐
                 │  parse args, own the run loop  │
                 └───────┬─────────────┬──────────┘
                         │             │
   ┌─────────────────────▼──┐      ┌───▼──────────────┐
   │ pd-scan                │      │ pd-server        │
   │  walker + worker pool  │      │  JSON-RPC for GUI│
   │  writes: items,        │      └───┬──────────────┘
   │  content_hash,        │           │
   │  fingerprint,         │      (same public fns)
   │  corruption           │           │
   └───┬────────┬────────┬──┘           │
       │        │        │              │
  pd-decode  pd-hash  pd-integrity      │
       │        │        │              │
       └────────┴────────┴──────────────┘
                         │
                  ┌──────▼───────┐   reads SQLite, writes nothing to user data
                  │ pd-cluster   │
                  │ bands → SSIM │
                  │ hub union-find│
                  └──────┬───────┘
                         │
                  ┌──────▼───────┐   writes a PLAN (JSON), still no mutation
                  │ pd-plan      │
                  │ guards       │
                  └──────┬───────┘
                         │
                  ┌──────▼───────┐   the ONLY crate that mutates user data
                  │ pd-apply     │
                  │ journal → op │
                  └──────────────┘
```

**Dependency rule:** arrows point one way only. `pd-core` depends on nothing but
serde/thiserror/blake3. If you find yourself wanting `pd-cluster` to call
`pd-scan`, you want an event or a query instead.

**Why the split at pd-plan/pd-apply:** the plan is a file. A human can read it,
diff it, edit it, mail it. The apply step is dumb and mechanical. That is what
makes "nothing is destroyable" a property of the system rather than a promise
in the UI.

**Why a server instead of the GUI calling the CLI:** a running scan is a
long-lived stateful process. Shelling out per click would lose progress,
spawn a decoder pool per request, and make cancellation a `kill -9` race.
