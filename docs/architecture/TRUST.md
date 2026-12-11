# StrataTrust acceptance preparation

[简体中文](../zh-CN/architecture/TRUST.md) · [Index](../INDEX.md)

[Plan 033](../roadmap/PLAN.md#pr-033) covers local signatures, publishers, certificate chains, file integrity, origin evidence and update differences for PL-22 and REQ-07.03. Plans 018, 021 and 028 provide process observations, file history and filtering. The sequence places 058 before 033. This draft records sample verification and the proposed plugin acceptance contract. Product implementation and host integration remain open. [Phase 2 review](../records/STATUS.md#phase-2-review).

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
