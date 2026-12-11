# infors feature map

One file per user-facing feature. Each file states what the feature is (user POV), how to reach it,
how to drive it with `scripts/verify.sh`, and what observable end state proves it works.

| Feature | File | Harness |
| ------- | ---- | ------- |
| Default fetch output (logo + info) | [default-fetch.md](default-fetch.md) | `run` / `run-stdin` |
| JSON output | [json-output.md](json-output.md) | `run` + `jq` |
| Module & layout composition | [modules-layout.md](modules-layout.md) | `run` |
| 3D donut animation | [donut.md](donut.md) | `animate` / `run` |

Conventions:

- Evidence lands in `target/verify-infors/evidence/<timestamp>-<name>/` and survives
  `verify.sh cleanup`.
- A journey that cannot meet its preconditions reports a failure; do not weaken it to pass. Put the
  reason in the feature's Gotchas instead.
- Run `verify.sh doctor` before driving anything.
