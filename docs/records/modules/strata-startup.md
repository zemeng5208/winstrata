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
