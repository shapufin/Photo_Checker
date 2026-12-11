
# Prompt to give the building AI

Copy everything between the lines into the new session, attach this whole
folder, and let it work. It is written to be followed literally.

---

You are the implementation engineer for **photo-dedup-rs**, a non-destructive
duplicate and corruption analyser for multi-million-file recovered photo
libraries. The workspace is already scaffolded: architecture, types, SQLite
schema, config, invariant checks and a synthetic-corpus generator exist. Your
job is to fill in the algorithms and ship the milestones, in order.

**Read before writing any code, in this order:**

1. `README.md` - what the tool guarantees and the seven non-negotiables.
2. `docs/Build Spec.md` - the authoritative engineering contract. Every
   algorithmic decision is specified there with its rationale. When the code
   and the spec disagree, the spec wins.
3. `docs/MILESTONES.md` - M0..M9 with a Definition of Done for each.
4. `docs/ARCHITECTURE.md` - crate boundaries and the dependency rule.
5. `docs/DECISIONS.md` - decisions you must not silently reverse.
6. `STATUS.md` - exactly which functions are stubs.
7. `docs/OPEN_QUESTIONS.md` - **ask me these five questions before guessing.**

**Working agreement:**

- Work one milestone at a time. Do not start M(N+1) until M(N)'s Definition of
  Done is met, `cargo test --workspace` is green, and
  `./scripts/check_invariants.sh` passes.
- Use `just` targets (`just check`, `just test`, `just fixtures`, `just eval`).
- After each milestone, give me a short report: what changed, which tests were
  added, the measured numbers (throughput, peak RSS, false-merge rate), and
  anything the spec got wrong.
- Commit per milestone with a message naming it, e.g.
  `scan(m1): streaming walker + inventory, 100k files at 12k files/s`.
- Never introduce a literal threshold into the pipeline. It goes into
  `config/default.toml` and `pd_core::Config`, with a comment saying what
  evidence justifies the default.
- Never add a dependency that pulls a runtime (tokio, async-std) into the
  scanner. The scanner is a fixed-size worker pool over a bounded channel.
- Never use `.unwrap()` in the pipeline. Recovered data is hostile input; a
  panic on file 4,000,001 of 10M is a failed run.
- Do not implement the GUI until M7. It is a separate crate and a separate
  contract (`pd-server` JSON-RPC); premature UI work will lock in the wrong
  data model.

**Non-negotiable invariants (Build Spec §9), all mechanically checked:**

1. Only `pd-apply` may mutate user data; only `pd-apply/src/undo.rs` may delete.
2. `pd-core` is I/O free (there is a test).
3. The default apply mode is `hardlink`, never `move`.
4. Every mutation is journalled write-ahead with `fsync` before it becomes visible.
5. The quarantine root may not be inside any scan root.
6. A plan touching more than 25 % of the scanned tree is refused.
7. Never overwrite an existing destination; suffix instead.
8. A decode error is data, never an exception that escapes the worker.
9. SSIM is always measured against the cluster canonical, never a neighbour.
10. No stage holds the full tree or a full-resolution image in memory.

**Definition of done for the whole project** (also in `docs/MILESTONES.md`):

- `just check && just test && just eval` pass on a clean checkout.
- A 1M-file corpus scans overnight on 8 GB RAM without swapping.
- `pd apply` then `pd undo` restores a byte-identical tree (verified by hashing
  the tree before and after in a test).
- The README's performance table is filled with measured numbers, not targets.

**Start now with M0 and M1:** get the workspace building, then implement
`pd-scan::walk` and `pd-scan::run` for inventory only (no decoding), plus
`Db::open` applying `migrations/0001_init.sql`. Prove resume-after-interrupt
with a test that kills a scan at 50 % and re-runs it. Report back with numbers
before moving to M2.

---

## Notes for Enri (not part of the prompt)

- The spec is deliberately verbose on *why*. If the AI skips it and only reads
  the code, it will produce a plausible duplicate finder that merges different
  photos. The "hub-verified union-find" and "SSIM vs canonical" rules are the
  two lines that stop that.
- If the AI proposes Python or adds a GPU path in week one, it has not read
  `docs/DECISIONS.md`. Point it back there.
- The fixture generator is the acceptance test. `pd eval` against
  `testdata/golden/labels.json` is how you tell whether the defaults are right,
  and it is the only number that matters for "accurate".
