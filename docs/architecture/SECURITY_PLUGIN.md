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
