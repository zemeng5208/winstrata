# StrataSecurity module error register

[简体中文](../../zh-CN/records/modules/strata-security.md) · [Global errors](../ERRORS.md) · [Open items](../OPEN_ITEMS.md) · [StrataSecurity](../../architecture/SECURITY_PLUGIN.md)

This register tracks errors specific to `plugins/strata-security` and `core/src/plugins/security.rs` under [AG-63](../../../AGENTS.md#ag-63).

<a id="err-171"></a>

## ERR-171

- 2026-12-24 05:50 UTC · [087](../STATUS.md#pr-087), inherited from 037, Windows at `25ab95a4`. Confirmed by code inspection without modifying OS settings. In `src/windows.rs` follow the failed Defender registry read. Missing, wrong type and failed reads all yield `None` from `read_dword`. This branch reported enabled along with zero. Certificate enumeration errors took the same path as normal completion and could report an empty store. An unavailable TPM service setting also implied absence.
- [RegQueryValueExW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regqueryvalueexw) and [RegEnumKeyExW](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regenumkeyexw) distinguish failure and success. A failed read cannot establish enabled status. Only normal enumeration end establishes completion. Preserve observed settings, flag unavailable or partial reads, and check both live and native output using branch tests and real read-only Windows observations. Block 087 until corrected and retested.
- [TPM presence](https://learn.microsoft.com/en-us/powershell/module/trustedplatformmodule/get-tpm?view=windowsserver2025-ps), [volume protection](https://learn.microsoft.com/en-us/windows/win32/secprov/getprotectionstatus-win32-encryptablevolume) and [Defender runtime state](https://learn.microsoft.com/en-us/defender-endpoint/manage-tamper-protection-individual-device) have distinct status sources. The existing read-only queries report the TPM service setting, BootStatus and TamperProtection registry values and the real-time protection setting only. Preserve observations without inferring effective protection.
- `5559a2bb` passed [225 Windows](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273188) and [207 Ubuntu](https://github.com/zemeng5208/winstrata/actions/runs/51524937875/job/159237273672) tests. The Windows test covered a real absent value plus branch tests for zero, unexpected switch values, incomplete enumeration, observed configuration and unavailable input without elevation.
- Windows 10/11 and authorized elevated checks remain in [E2E-14](../OPEN_ITEMS.md#e2e-14).
- The matching regressions passed on the [087 candidate and main](../STATUS.md#post-087). Retain all attempts and client acceptance.
