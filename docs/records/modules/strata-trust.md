# StrataTrust engineering record

[简体中文](../../zh-CN/records/modules/strata-trust.md) · [Global errors](../ERRORS.md) · [Architecture](../../architecture/TRUST.md) · [OI-065](../OPEN_ITEMS.md#oi-065)

The 033 developer actively read the platform standard at fc2ee948d8517b72675596541c1a6c54dcabdf52. Windows 11 build 26200 ran the native plugin through Core under an ordinary user. The embedded, catalog-only, altered and unsigned samples, local zone, source reference, cache reuse, before/after history after host restart, scope changes and release on disable were exercised by cargo test --locked -p winstrata-strata-trust --test host. The test fixtures live in disposable user-owned directories. Client coverage is recorded in [OI-065](../OPEN_ITEMS.md#oi-065).

<a id="err-038"></a>

## ERR-038

Discovered December 11, 2026 during local 033 precommit testing on Windows 11 x64. The initial host run passed two of three tests. Inspecting a file created by a separate process returned provider windows.read_directory_changes, while the new test expected strata.trace. The trace protocol identifies the plugin as the source device and the Windows notification API as the provider. The erroneous assertion blocked acceptance of authentic provenance. The test now checks both identifiers and matches the exact event sequence and time to the original trace query. The corrected three tests passed, followed by four passing host workflows after adding scope-revocation coverage. Resolved before publication.
