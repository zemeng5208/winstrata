# StrataTrust file inspection

[简体中文](../zh-CN/architecture/TRUST.md) · [Index](../INDEX.md)

[Plan 033](../roadmap/PLAN.md#pr-033) covers local signatures, publishers, certificate chains, file integrity, origin evidence and update differences for PL-22 and REQ-07.03. Plans 018, 021 and 028 provide process observations, file history and filtering. The sequence places 058 before 033. The native plugin runs on demand through the existing plugin host. [Phase 2 review](../records/STATUS.md#phase-2-review).

## Host and evidence

The host registers the disabled official plugin when the native program is beside the runtime. After enabling it, call `trust.inspect` with `{"op":"inspect","path":"<absolute local file>"}`. Poll the returned job with the same path and caller using `{"op":"poll","path":"<same path>","job":1}`, substituting the actual job number. The same arguments with `cancel` cancel a pending inspection. Pause cancels pending evidence and disable exits the collector. Idle sessions perform no scans.

The host checks the caller's history permission, the current user's selected roots and file types, optional narrower host scope, and the self-event filter. It excludes the application's data directory. It pins the parent until the collector opens the regular file. The worker hashes in 64 KiB chunks. Windows denies writers while the handle is open. Both targets compare the open file and current path before accepting evidence. A 64-entry in-memory cache reuses only digests matched by volume, file ID, size, modification and change times. Signature and origin checks run again on each inspection.

Windows checks embedded Authenticode and installed SHA-256/SHA-1 catalogs using the open member handle. The result includes signature source, OS status, publisher and chain names, and a separate cache-only revocation result. Missing revocation material stays unavailable. A Zone.Identifier stream supplies the origin zone. A correlated file event retains the original device, provider, epoch, sequence and time. The association is with the observed path. An absent installer or writer identity stays unknown. Linux supplies file identity and SHA-256 and reports Windows signature and zone sources as unsupported. [WinTrust](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust) · [Catalog membership](https://learn.microsoft.com/en-us/windows/win32/api/mscat/nf-mscat-cryptcatadminenumcatalogfromhash).

Core keeps the latest and previous observations in the user's hybrid store. Files with a missing baseline, changed contents, changed signing evidence, or a replacement identity have separate outcomes. Requests and results use local plugin frames. File contents are never persisted by this inspection. The host checks the vault before reading or returning evidence.

## Windows 11 sample results

The checks ran under an ordinary user on x64 build 26200. WinVerifyTrust used the local URL cache with revocation checking disabled. Certificate counts are observations from that machine. Source files and computed hashes stayed local.

- The installed Python executable verified with an embedded signature, publisher Python Software Foundation and a four-certificate chain.
- Changing one text field in a temporary copy produced a different whole-file SHA-256 and `TRUST_E_BAD_DIGEST` (0x80096010). A workspace-built unsigned executable returned `TRUST_E_NOSIGNATURE` (0x800B0100) on the embedded check. Both SHA-256 and SHA-1 local catalog lookups returned ERROR_NOT_FOUND.
- The system's `cmd.exe` also returned `TRUST_E_NOSIGNATURE` on the embedded check. Looking up its SHA-256 catalog member in the installed catalog database and verifying that member against the open file succeeded. The publisher was Microsoft Windows and the chain contained three certificates. An unsigned classification requires checking the applicable catalog path as well. [Windows catalog verification](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_catalog_info).
- A test-created `Zone.Identifier` stream yielded zone 3. A zone is evidence about that stream. Attribution to a particular installer or application requires a linked source observation.

## Plugin acceptance

1. Enable the official plugin through the existing host and inspect a file inside the selected scope. Capture the signature source, trust result, publisher, chain, operating-system result and revocation evidence. Show an unavailable trust or revocation source explicitly. Keep unsigned files free of a malware classification.
2. Run the embedded, catalog-only, modified-copy and unsigned cases through the same plugin entry point. Verify local file identity across inspection and hashing. When a file changes during inspection, surface the change and avoid combining evidence from different versions. Keep file contents, hashes and origin metadata local.
3. Connect an observed process image or file event to its authorized source identity and timestamp. For a real update to a test-owned file, retain the before/after evidence and distinguish an observed replacement from a missing baseline. Hash on demand, reuse valid observations and apply the existing scope and self-event filter.
4. Verify denial outside scope, inaccessible and missing files, pause and resume, and disable while work is active. Check that work stops and file handles are released. Run the Windows checks on the actual merge candidate and verify that Windows trust dependencies stay out of other targets. [Platform isolation](../standards/PLATFORM_ISOLATION.md).

The samples establish native source behavior. Normal plugin calls and lifecycle evidence are tracked in [OI-065](../records/OPEN_ITEMS.md#oi-065). Full software lifecycle and cross-plugin search have separate downstream scenarios. [E2E-03](../roadmap/ACCEPTANCE.md#e2e-03) · [E2E-09](../roadmap/ACCEPTANCE.md#e2e-09).

## Concurrent history and long paths

The public inspect and poll requests use the full caller path. For an authorized long path the host sends bounded UTF-8 chunks over the existing native frames and holds the parent through the final open acknowledgement. Under the per-user writer lock the host compares each observation against the latest durable baseline. An older result delivered after a newer one reports superseded and leaves the baseline intact. Evidence timestamps, Core metrics and trust records survive independent writers and reopen. Windows 11 host tests also cover an encrypted workspace across lock and unlock. [ERR-039](../records/modules/core.md#err-039) · [ERR-040](../records/modules/strata-trust.md#err-040).

The collector acknowledges cancel and pause after the active worker releases its file. An authorized caller can immediately start the next inspection. [ERR-044](../records/modules/strata-trust.md#err-044).
