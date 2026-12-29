# Benchmarks

Baselines before budgets (PLAN §34/§38): no performance number may be
quoted without its hardware profile + fixture version attached.

## Run

```bash
cargo bench -p project-store   # smoke harness: create+migrate, inserts, audit, list
cd frontend && npm run build   # bundle sizes are part of the baseline record
```

## Profiles

Reference hardware profiles are defined in
`docs/architecture/compatibility-matrix.md` (ref-laptop = the budget
profile). Dev-machine runs are recorded with their actual environment and
must not be quoted as ref-laptop numbers.

## Results

Committed JSON under `results/` (one file per dated baseline run) with:
harness output timings, frontend dist sizes, toolchain versions, machine
profile. PHASE-13 turns ratified baselines into CI budgets (PLAN App. J.1
provisional budgets are *not* promises until then).
