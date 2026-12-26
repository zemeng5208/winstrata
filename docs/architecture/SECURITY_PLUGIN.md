# StrataSecurity

[简体中文](../zh-CN/architecture/SECURITY_PLUGIN.md) · [Plugin host](PLUGINS.md) · [037 status](../records/STATUS.md#pr-037) · [Module register](../records/modules/strata-security.md)

## Scope and objective reporting

`strata.security` (`winstrata-strata-security`) is a read-only native built-in plugin (disabled by default) that observes Windows security configuration, permissions, certificates, and non-system loaded modules and reports objective state without modifying policies, registries, or ACLs.

| Area | Behavior |
|---|---|
| Security posture | Read-only observation of Windows Defender Real-Time & Tamper Protection, Windows Firewall (Domain/Private/Public), UAC (`EnableLUA`, `ConsentPromptBehaviorAdmin`), process `TokenElevation`, UEFI Secure Boot, TPM service/spec, BitLocker status, and LSA protection (`RunAsPPL`, `LmCompatibilityLevel`). Inaccessible or unprivileged items stay explicitly labeled `inaccessible` or `unsupported`. |
| Certificates & roots | Read-only enumeration of `HKLM\...\SystemCertificates\{ROOT,CA}` and `HKCU\...\ROOT` thumbprint counts (or `/etc/ssl/certs` on the Linux reserve) with delta tracking across scans. |
| Authorized ACLs & modules | Read-only file/directory attribute and permission observation on host-authorized `audit_paths`, plus optional read-only non-system loaded module observation reusing `winstrata_kernel::capture()`. |

## Host boundary and platform coverage

- Core (`core/src/plugins/security.rs`) enforces running/unpaused state, `history.read`, `storage.private`, unlocked vault, and canonicalized authorized `audit_paths` (no symlinks/reparse points) before and after every `security.observe`, `security.items`, and `security.audit` call.
- All replies stay `<= 1,024` UTF-8 bytes via pagination, projecting `security.posture.changed`, `security.cert.changed`, `security.policy.changed`, `security.acl.changed`, and `security.module.observed` onto `EventBus`.
- **Windows 10/11 x64**: Existing pinned `windows-sys = "=0.61.2"` (`Win32_Foundation`, `Win32_Security`, `Win32_Storage_FileSystem`, `Win32_System_Registry`, `Win32_System_Threading`).
- **Linux technical reserve**: Zero extra crates (`src/linux.rs`), marking Windows-only checks `unsupported` while verifying POSIX permissions, `/etc/ssl/certs`, `/dev/tpm*`, and `EventBus` deltas (`AG-65`).

<a id="live-security"></a>

## 087 · Security status

Enable StrataSecurity in Plugins, save a monitoring folder and start live monitoring. Open Security status from plugin details or Processes & Activity. The default check reads system settings, process elevation and certificate stores. Choose monitoring roots or enter in-scope local files and directories, zero to four in total. Only attributes are inspected. The Windows read-only flag cannot establish effective write access. This view skips selected file contents and folder `security.json` files. It leaves the 037 baseline and paging cursor untouched.

Entries describe observed sources. Windows reports TPM service configuration, the BitLocker BootStatus and tamper registry values and other settings. Configuration cannot establish hardware presence, volume protection or effective real-time protection. Missing, denied and interrupted reads show unavailable or partial results. Certificate entries show counts and limited thumbprint samples. See [ERR-171](../records/modules/strata-security.md#err-171).

Only after separately enabling StrataProcess, authorizing process scope and selecting loaded files does the host request a [real process sample](PROCESS.md#module-projection). The process, image and loaded path must all be in scope. Show at most 32 rows with the original sequence and sample time. This option starts off. Stopping Process leaves independent checks available. Withdrawing Security invalidates both modes. See [ERR-172](../records/modules/core.md#err-172).

A second check compares just the two results on this page. Match attributes by full path, loaded files by PID, start time and path, and other entries by category and source ID. Retain prior evidence for missing observations without inferring deletion. Discard results on selection change, clear, navigation, hiding, lock, revocation or relevant provider changes. Preserve native scan, audit and event interfaces. See the [internal protocol](PROTOCOLS.md#security-view), [authorization and grouping](PLUGINS.md#security-view) and [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14).

<a id="shared-persistence"></a>

## 092 · Shared persistence verification

[Shared persistence](PLUGINS.md#shared-persistence) adds host-only `invoke_raw` instructions on `security.observe`: `persistence-v1/services/<chunk>` (`<= MAX_TRANSFER`), `persistence-v1/startup/<chunk>` (`<= MAX_TRANSFER`), `persistence-v1/build`, `persistence-v1/page/<json>`, `persistence-v1/next`, `persistence-v1/forget` and `persistence-v1/clear`. Host `invoke_payload` blocks `persistence-v1/` from public `PluginHost::call`, and the public entry point also rejects non-JSON payloads.

`persistence-v1/build` builds one immutable in-memory `PersistenceCache` and returns page 0 via `wire::Transfer` (`24` rows per page, `<= 32` frames). Subsequent `page` calls filter by `kind` and `flaggedOnly` at any `offset` with zero resampling and without renewing the idle lock. `pause`, `stop`, `disable`, `fault` and last-reader `persistence-v1/forget` drop `PersistenceCache` immediately. This view is fully isolated from the 037 `SecurityEngine` (`security.json`, baseline, cursor) and 087 `security-view`.

Rows carry only the **9 objective configuration flags** (`auto_start`, `non_system_path`, `unquoted_spaces`, `config_unavailable`, `exit_nonzero`, `binary_absent`, `disabled`, `partial_read`, `machine_scope`) and never produce heuristic or malware verdicts. On `/activity/security`, `<PersistenceReading />` mounts as an independent card allowing optional running `StrataServices` and `StrataStartup` checkboxes, resetting `flaggedOnly = false` on every fresh `open`, and clearing immediately on navigation, hide, lock, scope change or provider PID change. See [protocol](PROTOCOLS.md#shared-persistence) and [E2E-14](../roadmap/ACCEPTANCE.md#e2e-14).
