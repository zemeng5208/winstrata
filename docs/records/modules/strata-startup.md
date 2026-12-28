# Startup plugin error register

[简体中文](../../zh-CN/records/modules/strata-startup.md) · [Global register](../ERRORS.md)

Authoritative error records for `plugins/strata-startup`.

Windows Run keys, startup folders, StartupApproved, shortcut local paths, and Task Scheduler were not observed on the Linux authoring host. That limit is [OI-049](../OPEN_ITEMS.md#oi-049). It is not an error. [ERR-021](strata-services.md#err-021) belongs to `plugins/strata-services`. See the current Services record for its status.

<a id="err-140"></a>

## ERR-140

- 2026-12-16 00:40:04 UTC · [079](../STATUS.md#pr-079) · [Register](../ERRORS.md#err-140) · [#86](https://github.com/zemeng5208/winstrata/issues/86) · Windows Server 2022 / Ubuntu 24.04.
- Reviewing the pattern in [ERR-139](strata-services.md#err-139) exposed a stale Startup count in `session::held_checkpoint`. The ordinary main run did not report a Startup failure.
- [Real capture control](https://github.com/zemeng5208/winstrata/actions/runs/49685431623) delayed publication for 580 ms only in the test branch after incrementing the second real sample. Linux and Windows replied in 331 and 400 ns, respectively. Memory showed two. The file showed one at reply and at 450 ms and two at 900 ms. The atomic flag signalled intent before the worker published its checkpoint.
- Require the worker to finish in-flight work and its checkpoint before confirmation. Reject failure. [Targeted retest](https://github.com/zemeng5208/winstrata/actions/runs/49715988046) ran four rounds of the integration suite on each host with additional immediate checks. At the same delay the file showed two at reply, 450 ms and 900 ms. Original timeouts, events, resume and release assertions remain. Verify the actual candidate and main.

See [ERR-144](core.md#err-144) for the related host shutdown defect.

<a id="err-150"></a>

## ERR-150

- 2026-12-17 00:16:43 UTC · [079](../STATUS.md#pr-079) · [#87](https://github.com/zemeng5208/winstrata/pull/87) · [Register](../ERRORS.md#err-150) · [Windows Server 2022](https://github.com/zemeng5208/winstrata/actions/runs/49939252886/job/153922681922).
- Run `cargo test --locked --workspace` on candidate `3391ef75` at `16b34536`. The real window attached after 6.802 s. In `dropping_the_regular_host_finishes_all_sampler_checkpoints`, Process and Services reached three samples. Startup stayed below three at the 8 s assertion in `apps/desktop/tests/plugin_activation.rs:684`. The shutdown, reopen and final file assertions did not run in that case. Twelve other desktop activation tests passed. Windows and aggregate gates blocked.
- Unlike [ERR-140](#err-140) the failure precedes pause or shutdown. No prior count or worker error in the original log. Measure source reads, publication and progress in the full parallel workload. Keep all three samplers, existing assertions, cadence and deadline.

- [Three Windows hosts](https://github.com/zemeng5208/winstrata/actions/runs/49940184754) each ran four complete parallel activation suites. All 156 cases passed. The first scan took 2,432–3,671 ms in Task Scheduler, compared with 20–46 ms to publish the first batch. Registry and startup folders took at most 3 ms together. No publication failure was recorded.
- [Four-host breakdown](https://github.com/zemeng5208/winstrata/actions/runs/49940903713) · All read 165 task files. Per-path metadata calls took 721 and 867 ms. [Directory entries](https://doc.rust-lang.org/std/fs/struct.DirEntry.html#method.metadata) supplied metadata in 0.129 and 0.114 ms on two other hosts. File reads still consumed 1.46–6.18 s. The slowest case took 7.431 s in tasks and 7.484 s through publication. The measurements establish cold sequential I/O as a risk to the first samples. They cannot reconstruct the exact stalled call on the failed host.
- [Startup](../../architecture/STARTUP.md#task-scan) now overlaps independent first reads and enforces a size bound on each open file. Preserve the XML parser, order, gaps and single-threaded subsequent scans. No preloading in the test or reuse of a previous sample.
- 2026-12-18 · [Three Windows Server 2022 hosts](https://github.com/zemeng5208/winstrata/actions/runs/50199408753) each passed four full desktop activation suites and one Startup suite, 195 checks in total. First task scans took 3,277, 1,820 and 1,811 ms. First publications took 3,314, 1,861 and 1,855 ms with 168 facts and 168 events each. The Startup count check observed three samples in 3,243, 2,282 and 2,422 ms. Different VMs preclude a paired speedup estimate. Keep the assertion and report the count and error marker presence only on failure. Actual candidate and main pending.

- 2026-12-18 · ERR-140 and 150 passed regular shutdown, cold-read order comparisons and [main with all plugins](https://github.com/zemeng5208/winstrata/actions/runs/50208491287/job/154846834447). Startup acknowledged in 1.151 ms and resumed under the same PID after 900 ms. Preserve the original incident and deadline. [Candidate](https://github.com/zemeng5208/winstrata/actions/runs/50201178342) `a499916e` and [merged main](https://github.com/zemeng5208/winstrata/actions/runs/50208288082) `7110095b` matched by tree and both parents. Both passed 410 Windows and 381 Linux tests and the aggregate check. See [retest evidence](../STATUS.md#post-079).

<a id="err-230"></a>

## ERR-230

- [Register](../ERRORS.md#err-230) · 096 · 2026-12-28 00:52 UTC · [52197999763](https://github.com/zemeng5208/winstrata/actions/runs/52197999763)
- Review of the isolated Windows timing branch 53d1bc49 found references to `super::windows` from `windows_cache.rs`. The startup library declares `windows.rs` as `host`. Stopped only that superseded diagnostic before taking any timing result. No product change or gate cancellation.
- Use the declared `super::host` in the temporary timing probe and repeat the three Windows runs at the original limits. [Replacement](https://github.com/zemeng5208/winstrata/actions/runs/52198043619).
- The replacement compiled and executed on all three hosts. Two completed. The remaining run localized [ERR-221](desktop.md#err-221) to the Services request. No diagnostic module changes ship.
