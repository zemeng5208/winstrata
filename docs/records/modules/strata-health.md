# StrataHealth engineering record

[简体中文](../../zh-CN/records/modules/strata-health.md) · [Global errors](../ERRORS.md) · [Architecture](../../architecture/HEALTH.md)

<a id="err-090"></a>

## ERR-090

- Error ID: ERR-090
- Discovery time: 2026-12-12 08:12 UTC
- Related PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- Environment: Windows Server 2022 · Rust 1.100.0 · `a2674e1` · [GitHub Actions](https://github.com/zemeng5208/winstrata/actions/runs/48950782621/job/150557215107)
- Reproduction method: Run `cargo test --locked -p winstrata-strata-health --test diagnose -- --test-threads=2`. Timing made the failure intermittent.
- Evidence: Both new dependency regressions passed on Windows. The later health absence case failed creating a directory at `diagnose.rs:32` with Windows error 183 (AlreadyExists). The second health case in the process passed.
- Root cause: Parallel tests can read the same clock tick in one process. The original PID and timestamp allocator had no recovery on collision. The previous creator of that directory is unknown. See [ERR-046](strata-trust.md#err-046).
- Impact: The test stopped before opening the host and interrupted the Windows suite. No product data impact was observed.
- Fix plan: Use a process-local atomic serial with exclusive directory creation. Try at most 128 names and advance only on AlreadyExists. Drop the host before removing only the directory claimed by the case. Preserve concurrency and all existing assertions.
- Retest result: On Debian, reserve serial zero with a marker before each two-thread run. Sixteen runs passed all 32 cases. All 16 marker files remained intact and no new directory remained. The integrated preview passed five health cases and the MSVC all-target check.
- Current state: Fixed and retested locally. Windows candidate results on [#51](https://github.com/zemeng5208/winstrata/pull/51/checks).
