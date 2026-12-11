---
name: verify-infors-formal
description: Exhaustively verify the get_bar invariant in infors (every u8 percentage is total and renders 14 blocks). Use before or after changing src/modules/utils.rs get_bar or any code that feeds it a percentage.
---

# Verify infors: get_bar invariant

**Property:** for every possible percentage (`u8`, all 256 values), `get_bar` returns exactly 14
block glyphs between `[` and `]` without panicking.

**Harm:** a percentage above 107 underflows the empty-block count: debug builds panic and release
builds allocate a gigantic string, so a malformed `df`/battery reading can crash or exhaust memory
in a tool that is supposed to be fast and safe.

## Target

- Code under verification: `get_bar` in `src/modules/utils.rs`.
- Callers include the disk module (`parse_disk_output`, percent parsed from `df`) and any future
  percentage consumer.

## Tool and why

The input domain is finite (`u8`), so an exhaustive test over all 256 inputs is a complete proof of
the property - there is no sampling and no hand-written model. A Rust verifier such as Kani would
add nothing here beyond the same coverage at a much higher cost, and none is installed in this
environment. The check is a plain `#[test]` in the same module as the function, so it exercises the
real code.

## Run it

```bash
.opencode/skills/verify-infors-formal/scripts/check.sh
```

Equivalent raw command:

```bash
cargo test bar_invariant_holds_for_every_u8
```

The test runs in the normal suite (and in CI) now that it passes.

## Current status: PASSING

- History: the check found `get_bar(108)` underflowing (`108 * 14 / 100 = 15`, then `14 - 15`:
  panic in debug, enormous allocation in release). It was fixed by clamping `filled_blocks` to
  `total_blocks` in `src/modules/utils.rs`.
- The property was confirmed to discriminate before the fix: with the clamp the check passed, and
  with the clamp removed it failed again. Keep it that way - do not weaken the assertion to make a
  regression pass.

## Coverage record

| File | Function | Covered |
| ---- | -------- | ------- |
| `src/modules/utils.rs` | `get_bar` | all 256 `u8` inputs: no panic, bracketed, 14 block glyphs |

Sync commit: `91dc612` plus the uncommitted `get_bar` clamp. Move this commit forward once the fix
lands in git and the check still passes.

## Real bug or modeling error?

There is no model: the test calls the real function with real inputs. A failure is the bug itself.
If the test itself is wrong (e.g. the expected glyph count changes), the failure message prints the
offending `percent` and the produced bar - read it before blaming `get_bar`.

## When the change is intended

If `get_bar`'s contract changes (different width, different glyphs), update the assertions and the
property above, rerun the check, and move the sync commit forward only after confirming the check
describes the new code. If the covered code changes but the contract should not, keep the check as
is and treat a failure as a regression. Out-of-range percentages are clamped to a full bar; if that
policy changes (e.g. to reject), update the property and this skill deliberately.

## What this does not cover

- The visual quality of the bar or the meaning of a percentage.
- Callers passing nonsensical percentages (the proof covers totality, not semantics).
- `get_bar` in release vs debug beyond the domain argument above.
