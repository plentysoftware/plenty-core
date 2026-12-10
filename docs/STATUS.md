# Plenty Core: status

## Version

0.1.0 (not released), 10 December 2026. A workspace of seven empty crates that builds and tests.

## What's here

- `docs/PLAN.md`: the whole move to Rust (draft, waiting for Declan's approval).
- `docs/PLENTY-CORE.md`: the guide. `docs/PLENTY-CORE-PLAIN.md`: the same idea in plain words.
- `docs/HANDOVER-PLENTY-CONNECT.md`: the server rewrite and the phone app's move.
- `docs/PLENTY-SOFTWARE-STANDARD-EDITION-2.md`: the draft standard; it moves to `plenty-apps/docs/` when approved.

## Held (waiting for Declan's go)

- Everything. Nothing is built until the plan is approved and its decisions (PLAN §11) are answered.

## Next (once approved)

1. Phase 0: test vectors from the Kotlin and Node code; the server's tests made black-box.
2. Phase 1: `plenty-model`, `plenty-crypto`, `plenty-protocol`, `plenty-testkit`.

## Open questions

- PLAN §11, decisions 1 to 7.
- This workspace has stable Rust only and can't download a pinned toolchain; CI will pin the exact version.
