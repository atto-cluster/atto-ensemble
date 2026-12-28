# Testing

This repo is qualified by a Rust contract model plus an Atto fixture, per
the mandatory language policy in README.md: Rust and Atto are the only
implementation and testing languages, negative cases are required, skipped
cases never count as passing, and runs record exact revisions and outcomes.

## How to run

```bash
cargo test --all-targets
```

The CI contract workflow (`.github/workflows/contract.yml`) runs the same
command on every push and pull request.

## Rust contract model — `tests/model.rs`

A std-only model of the ensemble contract: weighted routing, zero-weight
idleness, weight-table validation and deterministic rebalancing. Each
rule carries a positive and a negative case:

- `routing_is_weighted_not_random` — a member's share matches its weight.
- `zero_weight_members_receive_nothing` — zero weight is honoured.
- `a_malformed_weight_table_is_rejected` — the sum must match the
  declared total.
- `rebalancing_is_deterministic` — same membership and weights give the
  same routing.

Seeded tests use a deterministic LCG so a failure is replayable from the
same seed.

## Atto fixture — `atto/ensemble.atto`

The same rules expressed in Atto. Marked NOT_EXECUTED: the Atto backend
for this repo is not yet verified, so the fixture is a written contract,
not a passing test, until a backend runs it. Outcomes will be recorded
here with the exact revision.

## Qualification areas

README.md names: weighted routing, membership changes and deterministic
rebalancing. Covered today by the routing and validation cases;
membership-change handling is tracked as an issue in this repo.