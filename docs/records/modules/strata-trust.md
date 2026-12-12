# StrataTrust engineering record

[简体中文](../../zh-CN/records/modules/strata-trust.md) · [Global errors](../ERRORS.md) · [Architecture](../../architecture/TRUST.md) · [OI-065](../OPEN_ITEMS.md#oi-065)

The 033 developer actively read the platform standard at fc2ee948d8517b72675596541c1a6c54dcabdf52. Windows 11 build 26200 ran the native plugin through Core under an ordinary user. The embedded, catalog-only, altered and unsigned samples, local zone, source reference, cache reuse, before/after history after host restart, scope changes and release on disable were exercised by cargo test --locked -p winstrata-strata-trust --test host. The test fixtures live in disposable user-owned directories. Client coverage is recorded in [OI-065](../OPEN_ITEMS.md#oi-065).

<a id="err-038"></a>

## ERR-038

Discovered December 11, 2026 during local 033 precommit testing on Windows 11 x64. The initial host run passed two of three tests. Inspecting a file created by a separate process returned provider windows.read_directory_changes, while the new test expected strata.trace. The trace protocol identifies the plugin as the source device and the Windows notification API as the provider. The erroneous assertion blocked acceptance of authentic provenance. The test now checks both identifiers and matches the exact event sequence and time to the original trace query. The corrected three tests passed, followed by four passing host workflows after adding scope-revocation coverage. Resolved before publication.

<a id="err-040"></a>

## ERR-040

Discovered December 11, 2026 on Windows 11 x64 build 26200, PR #47 head 9de0926. A file inside twelve nested Chinese directory names passed the user's scope check but failed to start with “filter payload does not fit a plugin frame”. The complete authorized path exceeded the 1,024-byte native frame field. Short authorized paths passed in the same run. The host now sends long paths in bounded UTF-8 chunks after authorization, holds the parent until the worker opens the file and binds polls to the original caller, path and job. The public API and frame limit are unchanged. The same real file produced a complete report, a cached repeat and an explicit denial after scope removal. Fixed and retested on Windows 11. The concurrent-history defect found in the same six-case run is [ERR-039](core.md#err-039). [Global register](../ERRORS.md).

<a id="err-043"></a>

## ERR-043

On December 11, 2026, all eight ordinary-user Windows 11 host tests failed at test merge 0875848. An authorized inspection reached its result but the host returned permission_denied. Completed native jobs consume their active ticket before result decoding. The final scope check incorrectly treated the consumed ticket as revocation. The host now compares the actual persisted scope before and after result transfer, separately from ticket lifetime. A changed scope still denies the result. The host regression suite exercises both a successful delivery and a genuinely revoked scope. [Candidate runs](https://github.com/zemeng5208/winstrata/pull/47/checks) · [Global register](../ERRORS.md).

On test merge a638a21 the hosted Linux and Windows host suites delivered completed observations and denied revoked scope. The separate timing failure below was found on Windows 11. [CI run](https://github.com/zemeng5208/winstrata/actions/runs/48745020834).

<a id="err-044"></a>

## ERR-044

Discovered December 11, 2026 in PR #47 on an exact Windows 11 checkout of a638a21. Revoking the active scope cancelled the old request. A new authorized inspection immediately afterwards sometimes returned busy. Seven of eight host tests passed in that run. The collector acknowledged cancellation as soon as it set its stop flag. The old worker could still own the file and occupy the job slot. Explicit cancel and pause now join the worker before acknowledging completion. Disable and stop release the process through the host supervisor. The regression immediately opens the cancelled file for exclusive writing and starts another inspection. All eight host workflows passed eight consecutive times under the ordinary Windows 11 user. [Global register](../ERRORS.md).

<a id="err-046"></a>

## ERR-046

Discovered on December 11, 2026 while testing PR #47 merge candidate 8886caa on Windows 11. One of eight parallel host tests failed in TestDir::new before starting Core, with Windows error 183 (AlreadyExists). The old fixture combined the process ID with the wall clock. Two tests in one process can sample the same tick. Each test now requests an atomic serial and claims its directory using create_dir, retrying an already occupied name. Tests remove only directories they successfully created. Twelve consecutive eight-thread runs passed all 96 host cases. [Global register](../ERRORS.md).

<a id="err-059"></a>

## ERR-059

2026-12-11 23:13 UTC, Debian 13 x64, draft #47, `1911c18` with `c40e1bf`. [Register](../ERRORS.md) · [Retest](../STATUS.md#pr-033-sync)

The scope revocation test configured a directory directly and attempted to clear the scope before setup completed. This correctly returned InvalidInput under 059, so the pending-result assertion never ran. The host fixture now selects a location, sets the first scope and explicitly skips optional steps via onboarding. The pending and subsequent access checks still require permission denial. All six Linux host cases passed.

<a id="after-060"></a>

## Integration after 060

On 2026-12-11 at 23:51 UTC Rust 1.100 Clippy with `--all-targets --no-deps -- -D warnings` rejected constant-size `chunks_exact(2)` in the Windows `Zone.Identifier` decoder. The decoder now reads complete two-byte units directly, retaining replacement characters for unpaired surrogates and reporting an odd-length stream as unavailable. The intermediate vector is gone. Both x64 targets passed the strict recheck. The host test `windows_zone_requires_complete_utf16_code_units` checks an actual UTF-16LE stream and the same stream with a trailing half unit. [Results](../STATUS.md#pr-033-after-060).
