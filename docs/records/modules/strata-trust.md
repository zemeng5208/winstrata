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
