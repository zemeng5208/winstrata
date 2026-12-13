# Script plugin

[简体中文](../zh-CN/architecture/SCRIPT.md) · [Index](../INDEX.md) · [Plugin host](PLUGINS.md) · [Language runtimes](RUNTIMES.md) · [Errors](../records/modules/strata-script.md) · [Plan 027](../roadmap/PLAN.md#pr-027)

Plan 027 is the official plugin `strata.script` in `plugins/strata-script`. The display name is StrataScript. The program is `winstrata-strata-script`. The direct prerequisites are plans 015 and 016. The process speaks the existing length-prefixed JSON frames. It does not add a frame operation.

## Registration

`PluginHost::open` registers `strata.script` only when `winstrata-strata-script` is a regular file beside the runtime passed to the host. The seeded entry is builtin, version 1.0.0, and stays disabled until enabled. Its capability is `script.workbench`. Its permissions are `event.subscribe`, `event.publish`, `storage.private`, and `history.read`. Its events are `script.started`, `script.finished`, and `script.faulted`. Third-party `install` still returns `builtin_closed`. `uninstall` still returns `builtin_retained`.

`invoke` of `script.workbench` carries a compact JSON payload of at most 1,024 bytes with no control characters. Script source travels as base64, in one part or in numbered parts, because a frame text field cannot hold raw newlines.

## Presets

The package directory contains only `manifest.json`. No preset script is shipped in the crate, the package, or the SDK. On start the plugin creates an empty `presets` directory and writes `preset.count` as the single character `0`. If that directory ever contains a file, workbench commands report `preset_present` and do not run scripts.

## Workbench

The workbench stores user scripts in the plugin private state. The languages are `python`, `javascript`, and `typescript`. A new script is disabled. The editor returns token kinds, keyword and identifier completion, and diagnostics for an empty script, an unclosed string, and unmatched brackets. Versions increment on edit. `hot-reload` replaces the source of an enabled script, and the next run uses that source. `export` and `import` move one script. An imported script stays disabled and is not a preset.

## Execution

Run, debug, and triggers execute the real interpreters the host passes at spawn, after `bind_languages`: `--python`, `--python-prefix`, `--node`, and `--node-prefix`. The host does not search `PATH` inside the plugin, because the plugin environment is cleared on Unix. If those arguments are absent, execution returns `toolchain_missing`. A declared module token is imported before the user script. A missing module returns `dependency_missing`, and the user script does not start. Each run has a 1.2 second limit. The child is then killed, and the result is `timeout`. Logs are JSON lines in the private state. Disable stops the scheduler, kills the child, and writes `released` containing `joined`.

## Permissions

The workbench uses the five existing permission names: `event.publish`, `event.subscribe`, `history.read`, `plugin.call`, and `storage.private`. `declare` puts a name in pending. `grant` accepts only a pending permission. `revoke` returns it to pending. `event.publish` is required before a run may record an emit. `event.subscribe` is required before an event trigger fires. `storage.private` is required before the child is given write access to its private directory.

The workbench operation `tag` does not execute an interpreter. It requires an enabled script and that script's own `plugin.call` grant. The manifest of `strata.script` does not gain `plugin.call`. With the grant, the operation returns `code` `tag_request` and the host forwards it to `strata.tag` as actor `script`. Without the grant it returns `permission_denied` and writes no tag. See [Tag plugin](TAG.md). The workbench operation `storage` has the same grant rule. With the grant, `configure`, `decline`, `propose`, and `status` return `storage_request` and the host forwards them to `strata.storage`. `confirm` returns `confirmation_required` and is not forwarded. See [Storage plugin](STORAGE.md).

## Triggers

A manual trigger is `run`. An event trigger is `ingest` with a matching event token. A schedule trigger uses `every_ms` of at least 200, on a background thread inside this process only. A condition trigger uses `field` `count` and `cmp` `gte` or `eq`. Plugin pause, and script pause or disable, skip triggers. Collection by `strata.process` and `strata.registry` stays unchanged.

## Debugging

Python uses `sys.settrace` on the real source. JavaScript and TypeScript run under Node with a line hook in a generated harness file under the private `debug` directory. That harness is not a preset. TypeScript uses Node `--experimental-strip-types`. `debug-start`, `debug-step`, `debug-continue`, and `debug-stop` use a pause file and a control file.

### TypeScript inside a project

For direct execution, `plugins/strata-script/src/execute.rs` creates `sources/package.json` exclusively with the two bytes `{}`. It accepts an existing regular file only if the contents match exactly. A conflict stops execution without replacing the file. The child has read-only access to the sources. Node can resolve both `import` and `require` in the existing `.ts` files without consulting a parent project. The debugger generates `wrapped.mts` and preserves the user's source and version.

For a TypeScript SDK entry without a sibling package file, `sdk/javascript/winstrata.mjs` temporarily registers a Node resolution hook for that entry URL only, using `module-typescript`. Other imports follow ordinary Node resolution. The hook is removed in `finally`. An entry with its own package file keeps Node's normal package behavior. The [Windows regressions](../records/modules/strata-script.md#err-095) use a real parent `package.json`, check that reads are denied and verify the file is unchanged.

<a id="containment"></a>

## Containment

When `libwinstrata_shim.so` is beside the runtime, each user-script child gets the same Landlock plus `LD_PRELOAD` shim as [plan 015](RUNTIMES.md). Read access covers the interpreter prefix, the loader paths, and the plugin state. Write access covers `debug` during debugging, and `private` only when `storage.private` is granted. If the shim or Landlock cannot be installed, the child is not started and the result is `isolation_unavailable`. [061](../records/STATUS.md#pr-061) uses the shared Windows AppContainer and Job Object. Sources are read-only, debugging can write its own directory, and private writes require the corresponding grant. Setup failure refuses execution. Each captured stream reads at most 4 KiB into memory. [OI-045](../records/OPEN_ITEMS.md#oi-045) tracks Windows evidence.

## Official page

The official page composes the existing shadcn-admin [Button](../../packages/ui/vendor/shadcn-admin/src/components/ui/button.tsx), [Input](../../packages/ui/vendor/shadcn-admin/src/components/ui/input.tsx), [Badge](../../packages/ui/vendor/shadcn-admin/src/components/ui/badge.tsx), [Textarea](../../packages/ui/vendor/shadcn-admin/src/components/ui/textarea.tsx), Card and Alert. The [desktop selector](FRONTEND.md) uses `opt-in` for the already authorized plugin. The workbench uses `script-workbench` on its running instance. The plugin switch and `enable-script` are separate actions. Enabling a draft from the current live session takes one click and grants no new permissions.

The desktop binds the Python minimum and exact Node version from `toolchains/runtimes.json` and the root `package.json`. Explicit `WINSTRATA_PYTHON` and `WINSTRATA_NODE` paths must be absolute files. On Windows the fallback is a fixed layout beside the executable or in the project's own build tree. The bridge accepts no interpreter paths or grant requests from the page. When binding fails, editing remains available and enabling a script reports `toolchain_missing`.

The host tracks up to 64 script IDs created in this live session. Saving a new script leaves it disabled. The page sends Base64 source in parts of up to 480 characters. The user can diagnose, highlight, complete, enable, run, trigger once and debug a saved script. Editing requires disabling it first. Manual triggering targets only that script. The page cannot set up scheduled or event triggers or forward cross-plugin commands.

Changing unrelated monitors preserves the workbench. Turning Script off or releasing the live session clears its ID list and requests that enabled drafts be disabled. Source files stay in private storage. A new session rejects old IDs. The page clears the saved ID, result and debug state when the instance changes. See [host regressions](../../apps/desktop/tests/plugin_activation.rs).

## Outside this plan

Plans 026, 028, 038, 043, and 045 are outside this plan. Plan 028 calls this workbench once per filter batch and falls back when that run fails. Snapshot comparison, the shared market, and MCP remain outside this plan. [E2E-07](../roadmap/ACCEPTANCE.md#e2e-07) and [E2E-12](../roadmap/ACCEPTANCE.md#e2e-12) stay open.
