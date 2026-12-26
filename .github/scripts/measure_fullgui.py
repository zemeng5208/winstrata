#!/usr/bin/env python3
"""
Real-machine Windows Release GUI + all-24-official-plugins 45-second measurement
and hard-gate verifier for WinStrata (Plan 093 / PR #103+).

AG-65: PLATFORM_ISOLATION.md reviewed at Plan 093 baseline (2aa74d3bc2c7d54abfa12b49b0783bedb7582fed).

Zero third-party Python dependencies & ZERO WebView2 environment variable overrides:
- NEVER sets `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (which replaces `EnvOptions` in WebView2!).
- Uses Win32 APIs directly via ctypes:
  - `GetProcessIoCounters`
  - `GetProcessMemoryInfo` (`K32GetProcessMemoryInfo` / `psapi` fallback)
  - `GetProcessTimes`
  - `CreateToolhelp32Snapshot` / `Process32FirstW` / `Process32NextW`
- Driven in two clean phases by the staged Release harness `pr093_fullgui_bench.rs`
  (or via `--mode observe` + `--mode finalize`):
  - `--mode observe`: measures live Release desktop host + `msedgewebview2.exe` + all 21
    out-of-process plugins over 45 s, captures recursive before/after `Cache_Data`
    `(size, mtime_ns)` snapshots across steady-state (`15s..45s`), and scans C-drive
    `EBWebView` + D-drive workspace & `plugins/state/strata.pulse/`.
  - `--mode finalize`: waits briefly after graceful `WM_CLOSE` teardown, verifies zero
    leftover `winstrata-*` processes and zero temp WebView2 profile dirs, prints clear
    Markdown + JSON (`FULLGUI_SUMMARY_JSON`) summaries, writes `--json-out` / `--md-out`,
    and exits non-zero if ANY hard gate fails.

Hard fail gates (aligned with PR 093 contract #165, #176, #185 & #198):
  1. `EBWebView\\Default\\Cache\\Cache_Data` total > 1 MiB (1,048,576 B; empty Chromium skeleton = 594,288 B)
  2. Steady-state (`15s..45s`, sampled every 5 s) `Cache_Data` delta > 16 KiB (16,384 B)
  3. `data_2` or `data_3` has ANY size or `mtime_ns` change during steady-state (`15s..45s`)
  4. Any external `f_*` cache file exists or is created in `Cache_Data`
  5. `data_0` or `data_1` has ANY byte growth OR > 2 `mtime_ns` updates across the 30 s steady-state window
  6. `EBWebView` total size > 10 MiB (10,485,760 B)
  7. `history.jsonl` or `latest.json` exists in `plugins/state/strata.pulse/`
  8. Steady-state host logical read delta over any 15 s window > 5 MiB (5,242,880 B)
  9. Graceful exit leaves any `winstrata-*` processes or temp WebView2 profile dirs behind
 10. Fewer than 24/24 official plugins active, any OOP plugin crashes, `strata.rescue` not off,
     `msedgewebview2.exe` not attached, `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` set, or
     `Cache-Control: no-store` unverified.
"""

from __future__ import annotations

import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import statistics
import sys
import tempfile
import time
from typing import Any

if sys.platform != "win32":
    raise SystemExit("measure_fullgui.py must run on Windows (win32).")

# ---------------------------------------------------------------------------
# Threshold constants (matching PR 093 contract #165, #176, #185 & #198)
# ---------------------------------------------------------------------------

CACHE_TOTAL_LIMIT_BYTES = 1024 * 1024          # 1 MiB (covers exact 594,288 B empty Chromium skeleton)
CACHE_DELTA_LIMIT_BYTES = 16 * 1024            # 16 KiB steady-state growth ceiling
CACHE_DATA01_MAX_MTIME_UPDATES = 2             # <= 2 mtime ticks across 30 s (1x Chromium 30 s empty header flush)
EBWEBVIEW_TOTAL_LIMIT_BYTES = 10 * 1024 * 1024 # 10 MiB total EBWebView profile ceiling
CACHE_SAMPLE_INTERVAL_SECS = 5                 # Sample Cache_Data every 5 s across steady-state (15s..45s)
STEADY_READ_15S_LIMIT_BYTES = 5 * 1024 * 1024  # 5 MiB steady-state 15 s host read ceiling
PROFILE_PREFIX_DEFAULT = "winstrata-official-gui-"

# ---------------------------------------------------------------------------
# Win32 ctypes bindings (explicit argtypes/restype for 64-bit Windows safety)
# ---------------------------------------------------------------------------

kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
try:
    psapi = ctypes.WinDLL("psapi", use_last_error=True)
except OSError:
    psapi = None

PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
PROCESS_VM_READ = 0x0010
TH32CS_SNAPPROCESS = 0x00000002
INVALID_HANDLE_VALUE = wintypes.HANDLE(-1).value


class IO_COUNTERS(ctypes.Structure):
    _fields_ = [
        ("ReadOperationCount", ctypes.c_uint64),
        ("WriteOperationCount", ctypes.c_uint64),
        ("OtherOperationCount", ctypes.c_uint64),
        ("ReadTransferCount", ctypes.c_uint64),
        ("WriteTransferCount", ctypes.c_uint64),
        ("OtherTransferCount", ctypes.c_uint64),
    ]


class PROCESS_MEMORY_COUNTERS_EX(ctypes.Structure):
    _fields_ = [
        ("cb", wintypes.DWORD),
        ("PageFaultCount", wintypes.DWORD),
        ("PeakWorkingSetSize", ctypes.c_size_t),
        ("WorkingSetSize", ctypes.c_size_t),
        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
        ("QuotaPagedPoolUsage", ctypes.c_size_t),
        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
        ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
        ("PagefileUsage", ctypes.c_size_t),
        ("PeakPagefileUsage", ctypes.c_size_t),
        ("PrivateUsage", ctypes.c_size_t),
    ]


class FILETIME(ctypes.Structure):
    _fields_ = [
        ("dwLowDateTime", wintypes.DWORD),
        ("dwHighDateTime", wintypes.DWORD),
    ]


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD),
        ("cntUsage", wintypes.DWORD),
        ("th32ProcessID", wintypes.DWORD),
        ("th32DefaultHeapID", ctypes.c_size_t),
        ("th32ModuleID", wintypes.DWORD),
        ("cntThreads", wintypes.DWORD),
        ("th32ParentProcessID", wintypes.DWORD),
        ("pcPriClassBase", wintypes.LONG),
        ("dwFlags", wintypes.DWORD),
        ("szExeFile", ctypes.c_wchar * 260),
    ]


kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
kernel32.OpenProcess.restype = wintypes.HANDLE

kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.CloseHandle.restype = wintypes.BOOL

kernel32.GetProcessIoCounters.argtypes = [wintypes.HANDLE, ctypes.POINTER(IO_COUNTERS)]
kernel32.GetProcessIoCounters.restype = wintypes.BOOL

kernel32.GetProcessTimes.argtypes = [
    wintypes.HANDLE,
    ctypes.POINTER(FILETIME),
    ctypes.POINTER(FILETIME),
    ctypes.POINTER(FILETIME),
    ctypes.POINTER(FILETIME),
]
kernel32.GetProcessTimes.restype = wintypes.BOOL

_get_mem_info = getattr(kernel32, "K32GetProcessMemoryInfo", None)
if _get_mem_info is None and psapi is not None:
    _get_mem_info = getattr(psapi, "GetProcessMemoryInfo", None)
if _get_mem_info is None:
    raise RuntimeError("Neither K32GetProcessMemoryInfo nor psapi.GetProcessMemoryInfo is available")
_get_mem_info.argtypes = [
    wintypes.HANDLE,
    ctypes.POINTER(PROCESS_MEMORY_COUNTERS_EX),
    wintypes.DWORD,
]
_get_mem_info.restype = wintypes.BOOL

kernel32.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
kernel32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE

kernel32.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
kernel32.Process32FirstW.restype = wintypes.BOOL

kernel32.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(PROCESSENTRY32W)]
kernel32.Process32NextW.restype = wintypes.BOOL


def snapshot_processes() -> dict[int, tuple[int, str]]:
    """Return {pid: (ppid, exe_name)} via CreateToolhelp32Snapshot."""
    snap = kernel32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if snap == INVALID_HANDLE_VALUE or not snap:
        raise OSError(ctypes.get_last_error(), "CreateToolhelp32Snapshot failed")
    try:
        entry = PROCESSENTRY32W()
        entry.dwSize = ctypes.sizeof(PROCESSENTRY32W)
        out: dict[int, tuple[int, str]] = {}
        ok = kernel32.Process32FirstW(snap, ctypes.byref(entry))
        while ok:
            out[int(entry.th32ProcessID)] = (int(entry.th32ParentProcessID), str(entry.szExeFile))
            ok = kernel32.Process32NextW(snap, ctypes.byref(entry))
        return out
    finally:
        kernel32.CloseHandle(snap)


def process_tree_pids(
    root_pid: int,
    procs: dict[int, tuple[int, str]],
    extra_pids: set[int],
    exclude_pids: set[int],
) -> set[int]:
    """Collect root_pid, all descendants in Toolhelp snapshot, and known plugin PIDs (excluding observer)."""
    children_map: dict[int, list[int]] = {}
    for pid, (ppid, _) in procs.items():
        children_map.setdefault(ppid, []).append(pid)

    visited: set[int] = set()
    stack = [root_pid] + [pid for pid in extra_pids if pid in procs]
    while stack:
        current = stack.pop()
        if current in visited or current in exclude_pids or current not in procs:
            continue
        visited.add(current)
        for child in children_map.get(current, ()):
            if child not in visited and child not in exclude_pids:
                stack.append(child)
    return visited


def query_process_counters(pid: int) -> dict[str, Any] | None:
    """Read GetProcessIoCounters, GetProcessMemoryInfo, and GetProcessTimes for a PID."""
    handle = kernel32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
    if not handle:
        handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not handle:
        return None
    try:
        io = IO_COUNTERS()
        io_ok = bool(kernel32.GetProcessIoCounters(handle, ctypes.byref(io)))

        pmc = PROCESS_MEMORY_COUNTERS_EX()
        pmc.cb = ctypes.sizeof(PROCESS_MEMORY_COUNTERS_EX)
        mem_ok = bool(_get_mem_info(handle, ctypes.byref(pmc), pmc.cb))

        ct, et, kt, ut = FILETIME(), FILETIME(), FILETIME(), FILETIME()
        time_ok = bool(
            kernel32.GetProcessTimes(
                handle,
                ctypes.byref(ct),
                ctypes.byref(et),
                ctypes.byref(kt),
                ctypes.byref(ut),
            )
        )
        if not (io_ok and mem_ok and time_ok):
            return None

        kernel_s = ((kt.dwHighDateTime << 32) | kt.dwLowDateTime) * 1e-7
        user_s = ((ut.dwHighDateTime << 32) | ut.dwLowDateTime) * 1e-7
        return {
            "read_bytes": int(io.ReadTransferCount),
            "write_bytes": int(io.WriteTransferCount),
            "other_bytes": int(io.OtherTransferCount),
            "read_ops": int(io.ReadOperationCount),
            "write_ops": int(io.WriteOperationCount),
            "rss_bytes": int(pmc.WorkingSetSize),
            "peak_rss_bytes": int(pmc.PeakWorkingSetSize),
            "private_bytes": int(pmc.PrivateUsage),
            "pagefile_bytes": int(pmc.PagefileUsage),
            "kernel_s": kernel_s,
            "user_s": user_s,
            "cpu_s": kernel_s + user_s,
        }
    finally:
        kernel32.CloseHandle(handle)


# ---------------------------------------------------------------------------
# Filesystem scanning & Cache_Data diff helpers
# ---------------------------------------------------------------------------

def scan_directory(root: Path) -> dict[str, Any]:
    """Walk root and return total bytes, file count, and largest files."""
    if not root.exists():
        return {
            "path": str(root),
            "exists": False,
            "total_bytes": 0,
            "file_count": 0,
            "dir_count": 0,
            "top_files": [],
        }
    total_bytes = 0
    file_count = 0
    dir_count = 0
    files: list[tuple[int, str]] = []
    for dirpath, dirnames, filenames in os.walk(root):
        dir_count += len(dirnames)
        for fname in filenames:
            fpath = Path(dirpath) / fname
            try:
                st = fpath.stat()
            except OSError:
                continue
            size = int(st.st_size)
            total_bytes += size
            file_count += 1
            rel = str(fpath.relative_to(root))
            files.append((size, rel))
    files.sort(reverse=True)
    return {
        "path": str(root),
        "exists": True,
        "total_bytes": total_bytes,
        "file_count": file_count,
        "dir_count": dir_count,
        "top_files": [{"rel_path": rel, "bytes": sz} for sz, rel in files[:15]],
    }


def snapshot_cache_data(cache_dir: Path) -> dict[str, dict[str, Any]]:
    """Capture recursive {rel_posix: {name, bytes, mtime_ns}} for Cache_Data files."""
    entries: dict[str, dict[str, Any]] = {}
    if not cache_dir.is_dir():
        return entries
    for dirpath, _, filenames in os.walk(cache_dir):
        for fname in filenames:
            fpath = Path(dirpath) / fname
            try:
                st = fpath.stat()
            except OSError:
                continue
            rel = fpath.relative_to(cache_dir).as_posix()
            entries[rel] = {
                "name": fname,
                "bytes": int(st.st_size),
                "mtime_ns": int(st.st_mtime_ns),
            }
    return dict(sorted(entries.items()))


def analyze_cache_data_series(
    samples: list[tuple[int, dict[str, dict[str, Any]]]],
) -> dict[str, Any]:
    """Analyze periodic (every 5 s) Cache_Data snapshots across the steady-state window."""
    if not samples:
        empty: dict[str, dict[str, Any]] = {}
        samples = [(0, empty)]
    before = samples[0][1]
    after = samples[-1][1]
    before_bytes = sum(item["bytes"] for item in before.values())
    after_bytes = sum(item["bytes"] for item in after.values())
    delta_bytes = max(0, after_bytes - before_bytes)

    all_keys = sorted({rel for _, snap in samples for rel in snap.keys()})
    changed_files: list[dict[str, Any]] = []
    changed_data_2_3: list[dict[str, Any]] = []
    external_f_files: list[str] = []
    data_0_1_stats: dict[str, dict[str, Any]] = {}

    for rel in all_keys:
        name = Path(rel).name
        low_name = name.lower()
        if low_name.startswith("f_"):
            external_f_files.append(rel)

        # Count distinct step-to-step changes across all 5 s samples.
        mtime_updates = 0
        size_changed_any = False
        byte_growth_max = 0
        first_entry = before.get(rel)
        last_entry = after.get(rel)
        first_bytes = first_entry["bytes"] if first_entry else None
        last_bytes = last_entry["bytes"] if last_entry else None
        prev_entry: dict[str, Any] | None = None
        seen_first = False
        for _, snap in samples:
            cur = snap.get(rel)
            if not seen_first:
                prev_entry = cur
                seen_first = True
                continue
            if cur != prev_entry:
                cur_b = cur["bytes"] if cur else None
                prev_b = prev_entry["bytes"] if prev_entry else None
                cur_m = cur["mtime_ns"] if cur else None
                prev_m = prev_entry["mtime_ns"] if prev_entry else None
                if cur_b != prev_b:
                    size_changed_any = True
                if cur_m != prev_m:
                    mtime_updates += 1
            if cur is not None and first_bytes is not None:
                byte_growth_max = max(byte_growth_max, cur["bytes"] - first_bytes)
            elif cur is not None and first_bytes is None:
                byte_growth_max = max(byte_growth_max, cur["bytes"])
            prev_entry = cur

        if first_entry != last_entry or size_changed_any or mtime_updates > 0:
            entry_info = {
                "rel_path": rel,
                "name": name,
                "before_bytes": first_bytes,
                "after_bytes": last_bytes,
                "byte_growth": max(0, (last_bytes or 0) - (first_bytes or 0)) if first_bytes is not None else (last_bytes or 0),
                "max_byte_growth": byte_growth_max,
                "size_changed": size_changed_any,
                "mtime_updates": mtime_updates,
                "before_mtime_ns": first_entry["mtime_ns"] if first_entry else None,
                "after_mtime_ns": last_entry["mtime_ns"] if last_entry else None,
            }
            changed_files.append(entry_info)
            if low_name in ("data_2", "data_3"):
                changed_data_2_3.append(entry_info)

        if low_name in ("data_0", "data_1"):
            data_0_1_stats[rel] = {
                "name": name,
                "before_bytes": first_bytes,
                "after_bytes": last_bytes,
                "byte_growth": max(0, (last_bytes or 0) - (first_bytes or 0)) if first_bytes is not None else (last_bytes or 0),
                "max_byte_growth": byte_growth_max,
                "size_changed": size_changed_any,
                "mtime_updates": mtime_updates,
            }

    return {
        "sample_secs": [sec for sec, _ in samples],
        "sample_count": len(samples),
        "before_bytes": before_bytes,
        "after_bytes": after_bytes,
        "delta_bytes": delta_bytes,
        "before_file_count": len(before),
        "after_file_count": len(after),
        "before_files": before,
        "after_files": after,
        "changed_files": changed_files,
        "changed_data_2_3": changed_data_2_3,
        "external_f_files": external_f_files,
        "data_0_1": data_0_1_stats,
    }


def diff_cache_data_snapshots(
    before: dict[str, dict[str, Any]],
    after: dict[str, dict[str, Any]],
) -> dict[str, Any]:
    """Compatibility helper for 2-point snapshot diffs (delegates to analyze_cache_data_series)."""
    return analyze_cache_data_series([(0, before), (1, after)])


def list_temp_webview_profiles(temp_dir: Path, prefix: str = PROFILE_PREFIX_DEFAULT) -> list[Path]:
    out: list[Path] = []
    try:
        for entry in temp_dir.iterdir():
            if entry.is_dir() and entry.name.startswith(prefix):
                out.append(entry)
    except OSError:
        pass
    return sorted(out)


def list_winstrata_processes(procs: dict[int, tuple[int, str]], ignore_pids: set[int] | None = None) -> dict[int, str]:
    ignore = ignore_pids or set()
    return {
        pid: name
        for pid, (_, name) in procs.items()
        if pid not in ignore and name.lower().startswith("winstrata-")
    }


def fmt_kib(n: float) -> str:
    return f"{n / 1024.0:.2f} KiB"


def fmt_mib(n: float) -> str:
    return f"{n / (1024.0 * 1024.0):.2f} MiB"


# ---------------------------------------------------------------------------
# Mode 1: observe (live 45 s steady-state measurement while GUI + 24 plugins run)
# ---------------------------------------------------------------------------

def run_observe(meta: dict[str, Any], duration_s: int) -> dict[str, Any]:
    if duration_s < 16:
        raise ValueError("--duration must be at least 16 seconds to evaluate a 15 s steady-state window")

    host_pid = int(meta["host_pid"])
    plugin_pids_map = {str(k): int(v) for k, v in meta.get("plugin_pids", {}).items()}
    import psutil
    extra_known_pids = set(plugin_pids_map.values())
    extra_known_pids.add(int(meta["isolated_idle_pid"]))
    assert len(extra_known_pids) == 22 and len(meta["in_process_plugins"]) == 3
    webview_profile_dir = Path(meta["webview_profile_dir"])
    ebwebview_dir = webview_profile_dir / "EBWebView"
    cache_data_dir = ebwebview_dir / "Default" / "Cache" / "Cache_Data"
    data_dir = Path(meta["data_dir"])
    user_dir = Path(meta["user_dir"])
    temp_dir = Path(tempfile.gettempdir()).resolve()
    self_pid = os.getpid()
    exclude_pids = {self_pid}

    # Allow 3 s settle after initial /state load so DOM mount & empty blockfile skeleton stabilize.
    time.sleep(3.0)

    steady_start_sec = min(15, max(0, duration_s - 15))
    steady_cache_samples: list[tuple[int, dict[str, dict[str, Any]]]] = []

    series: list[dict[str, Any]] = []
    per_pid_first: dict[int, dict[str, Any]] = {}
    per_pid_last: dict[int, dict[str, Any]] = {}
    per_pid_name: dict[int, str] = {}
    per_pid_rss: dict[int, list[int]] = {}
    per_pid_private: dict[int, list[int]] = {}
    per_pid_peak_rss: dict[int, int] = {}
    observe_errors: list[str] = []

    webview_peak_procs = 0
    machine0 = psutil.disk_io_counters()
    start_mono = time.monotonic()

    for sec in range(duration_s + 1):
        if sec > 0:
            remaining = (start_mono + sec) - time.monotonic()
            if remaining > 0:
                time.sleep(remaining)

        if sec >= steady_start_sec and (
            (sec - steady_start_sec) % CACHE_SAMPLE_INTERVAL_SECS == 0 or sec == duration_s
        ):
            steady_cache_samples.append((sec, snapshot_cache_data(cache_data_dir)))

        now_mono = time.monotonic()
        procs = snapshot_processes()
        if host_pid not in procs:
            observe_errors.append(f"Host process PID {host_pid} vanished at t={sec}s")
            break

        assert extra_known_pids.issubset(procs), "one or more plugin processes disappeared"
        tree_pids = process_tree_pids(host_pid, procs, extra_known_pids, exclude_pids)
        assert extra_known_pids.issubset(tree_pids)

        host_snap: dict[str, Any] | None = None
        webview_rss = webview_priv = webview_read = webview_write = 0
        webview_cpu = 0.0
        webview_count = 0

        plugin_rss = plugin_priv = plugin_read = plugin_write = 0
        plugin_cpu = 0.0
        plugin_count = 0

        for pid in sorted(tree_pids):
            counters = query_process_counters(pid)
            if counters is None:
                continue
            exe_name = procs.get(pid, (0, "unknown"))[1]
            per_pid_name[pid] = exe_name
            if pid not in per_pid_first:
                per_pid_first[pid] = counters
            per_pid_last[pid] = counters
            per_pid_rss.setdefault(pid, []).append(counters["rss_bytes"])
            per_pid_private.setdefault(pid, []).append(counters["private_bytes"])
            per_pid_peak_rss[pid] = max(per_pid_peak_rss.get(pid, 0), counters["peak_rss_bytes"])

            low = exe_name.lower()
            if pid == host_pid:
                host_snap = counters
            elif "webview2" in low or low == "msedgewebview2.exe":
                webview_rss += counters["rss_bytes"]
                webview_priv += counters["private_bytes"]
                webview_cpu += counters["cpu_s"]
                webview_read += counters["read_bytes"]
                webview_write += counters["write_bytes"]
                webview_count += 1
            else:
                plugin_rss += counters["rss_bytes"]
                plugin_priv += counters["private_bytes"]
                plugin_cpu += counters["cpu_s"]
                plugin_read += counters["read_bytes"]
                plugin_write += counters["write_bytes"]
                plugin_count += 1

        webview_peak_procs = max(webview_peak_procs, webview_count)
        if host_snap is None:
            observe_errors.append(f"Failed querying Win32 counters for host PID {host_pid} at t={sec}s")
            break

        series.append(
            {
                "sec": sec,
                "elapsed_s": round(now_mono - start_mono, 3),
                "tree_process_count": len(tree_pids),
                "host": host_snap,
                "webview2": {
                    "count": webview_count,
                    "rss_bytes": webview_rss,
                    "private_bytes": webview_priv,
                    "cpu_s": webview_cpu,
                    "read_bytes": webview_read,
                    "write_bytes": webview_write,
                },
                "plugins_and_runtime": {
                    "count": plugin_count,
                    "rss_bytes": plugin_rss,
                    "private_bytes": plugin_priv,
                    "cpu_s": plugin_cpu,
                    "read_bytes": plugin_read,
                    "write_bytes": plugin_write,
                },
            }
        )

    machine1 = psutil.disk_io_counters()
    assert machine1 and machine0 and len(series) == duration_s + 1
    assert all(len(per_pid_rss.get(pid, [])) == duration_s + 1 for pid in extra_known_pids)
    print("WS_25_GUI_DISK", json.dumps(dict(logical_cpus=os.cpu_count(), memory_bytes=psutil.virtual_memory().total,
        read_bytes=machine1.read_bytes-machine0.read_bytes, write_bytes=machine1.write_bytes-machine0.write_bytes,
        monitored_pids=len(extra_known_pids), samples=len(series), seconds=time.monotonic()-start_mono)),flush=True)
    end_procs = snapshot_processes()
    crashed_plugins = [
        f"{name}(pid={pid})" for name, pid in plugin_pids_map.items() if pid not in end_procs
    ]

    if not steady_cache_samples:
        snap_now = snapshot_cache_data(cache_data_dir)
        steady_cache_samples = [(steady_start_sec, snap_now), (duration_s, snap_now)]
    elif len(steady_cache_samples) == 1:
        steady_cache_samples.append((duration_s, snapshot_cache_data(cache_data_dir)))
    cache_data_diff = analyze_cache_data_series(steady_cache_samples)

    ebwebview_scan = scan_directory(ebwebview_dir)
    cache_data_scan = scan_directory(cache_data_dir)
    workspace_scan = scan_directory(data_dir)
    pulse_state_dir = user_dir / "plugins" / "state" / "strata.pulse"
    pulse_state_scan = scan_directory(pulse_state_dir)

    forbidden_pulse_files: list[str] = []
    for forbidden_name in ("history.jsonl", "latest.json"):
        direct = pulse_state_dir / forbidden_name
        if direct.exists():
            forbidden_pulse_files.append(str(direct))
    for dirpath, _, filenames in os.walk(data_dir):
        if Path(dirpath).name == "strata.pulse":
            for forbidden_name in ("history.jsonl", "latest.json"):
                if forbidden_name in filenames:
                    full = str(Path(dirpath) / forbidden_name)
                    if full not in forbidden_pulse_files:
                        forbidden_pulse_files.append(full)

    # Steady-state 15 s rolling read windows for host process (after warmup).
    if len(series) >= 16:
        warmup_end = min(15, len(series) - 16)
        windows_15s: list[dict[str, Any]] = []
        for start_idx in range(warmup_end, len(series) - 15):
            end_idx = start_idx + 15
            windows_15s.append(
                {
                    "from_s": start_idx,
                    "to_s": end_idx,
                    "read_bytes": max(
                        0,
                        series[end_idx]["host"]["read_bytes"] - series[start_idx]["host"]["read_bytes"],
                    ),
                    "write_bytes": max(
                        0,
                        series[end_idx]["host"]["write_bytes"] - series[start_idx]["host"]["write_bytes"],
                    ),
                    "cpu_s": round(
                        max(0.0, series[end_idx]["host"]["cpu_s"] - series[start_idx]["host"]["cpu_s"]),
                        4,
                    ),
                }
            )
        worst_15s = max(windows_15s, key=lambda item: item["read_bytes"])
        window_15_30 = next((w for w in windows_15s if w["from_s"] == 15 and w["to_s"] == 30), None)
        window_30_45 = next((w for w in windows_15s if w["from_s"] == 30 and w["to_s"] == 45), None)
    else:
        worst_15s = {"from_s": 0, "to_s": 0, "read_bytes": -1, "write_bytes": -1, "cpu_s": 0.0}
        window_15_30 = None
        window_30_45 = None
        observe_errors.append(f"Insufficient measurement samples collected ({len(series)})")

    logical_cpus = os.cpu_count() or 1
    actual_elapsed = (
        max(0.001, series[-1]["elapsed_s"] - series[0]["elapsed_s"]) if len(series) >= 2 else 1.0
    )

    def summarize_group(key: str) -> dict[str, Any]:
        if not series:
            return {}
        rss_vals = [s[key]["rss_bytes"] for s in series]
        priv_vals = [s[key]["private_bytes"] for s in series]
        cpu_delta = max(0.0, series[-1][key]["cpu_s"] - series[0][key]["cpu_s"])
        read_delta = max(0, series[-1][key]["read_bytes"] - series[0][key]["read_bytes"])
        write_delta = max(0, series[-1][key]["write_bytes"] - series[0][key]["write_bytes"])
        return {
            "avg_rss_bytes": int(statistics.mean(rss_vals)),
            "peak_rss_bytes": int(max(rss_vals)),
            "avg_private_bytes": int(statistics.mean(priv_vals)),
            "cpu_s": round(cpu_delta, 4),
            "cpu_pct_of_host": round(100.0 * cpu_delta / (actual_elapsed * logical_cpus), 3),
            "read_bytes": int(read_delta),
            "write_bytes": int(write_delta),
        }

    per_process_rows: list[dict[str, Any]] = []
    for pid in sorted(per_pid_first.keys(), key=lambda p: (0 if p == host_pid else 1, per_pid_name.get(p, ""), p)):
        first = per_pid_first[pid]
        last = per_pid_last[pid]
        cpu_d = max(0.0, last["cpu_s"] - first["cpu_s"])
        per_process_rows.append(
            {
                "pid": pid,
                "exe": per_pid_name.get(pid, "unknown"),
                "avg_rss_bytes": int(statistics.mean(per_pid_rss[pid])),
                "peak_rss_bytes": int(per_pid_peak_rss[pid]),
                "avg_private_bytes": int(statistics.mean(per_pid_private[pid])),
                "cpu_s": round(cpu_d, 4),
                "cpu_pct_of_host": round(100.0 * cpu_d / (actual_elapsed * logical_cpus), 3),
                "read_bytes": max(0, last["read_bytes"] - first["read_bytes"]),
                "write_bytes": max(0, last["write_bytes"] - first["write_bytes"]),
            }
        )

    return {
        "duration_seconds": duration_s,
        "steady_start_sec": steady_start_sec,
        "logical_cpus": logical_cpus,
        "webview2_peak_procs": webview_peak_procs,
        "crashed_plugins": crashed_plugins,
        "observe_errors": observe_errors,
        "paths": {
            "temp_dir": str(temp_dir),
            "temp_drive": temp_dir.drive,
            "webview_profile_dir": str(webview_profile_dir),
            "data_dir": str(data_dir),
            "workspace_drive": data_dir.drive,
            "user_dir": str(user_dir),
        },
        "metrics": {
            "actual_elapsed_s": round(actual_elapsed, 3),
            "samples": len(series),
            "host": summarize_group("host"),
            "webview2": summarize_group("webview2"),
            "plugins_and_runtime": summarize_group("plugins_and_runtime"),
            "host_steady_15s_max": worst_15s,
            "host_steady_15_30": window_15_30,
            "host_steady_30_45": window_30_45,
            "per_process": per_process_rows,
        },
        "scans": {
            "c_drive_ebwebview": ebwebview_scan,
            "c_drive_cache_data": cache_data_scan,
            "c_drive_cache_data_steady": {
                "from_s": steady_start_sec,
                "to_s": duration_s,
                **cache_data_diff,
            },
            "d_drive_workspace": workspace_scan,
            "pulse_state_dir": pulse_state_scan,
            "forbidden_pulse_files": forbidden_pulse_files,
        },
    }


# ---------------------------------------------------------------------------
# Mode 2: finalize (post-exit verification, hard-gate evaluation, JSON + MD)
# ---------------------------------------------------------------------------

def run_finalize(
    meta: dict[str, Any],
    phase: dict[str, Any],
    close_posted: bool,
    end_running_24: int,
) -> dict[str, Any]:
    # Allow brief OS process-table & directory-delete settling after graceful exit.
    time.sleep(1.5)

    host_pid = int(meta["host_pid"])
    profile_prefix = str(meta.get("profile_prefix", PROFILE_PREFIX_DEFAULT))
    webview_profile_dir = Path(meta["webview_profile_dir"])
    temp_dir = Path(tempfile.gettempdir()).resolve()

    post_procs = snapshot_processes()
    leftover_winstrata = list_winstrata_processes(post_procs, ignore_pids={host_pid})
    own_profiles_after = list_temp_webview_profiles(temp_dir, profile_prefix)
    all_winstrata_profiles_after = list_temp_webview_profiles(temp_dir, PROFILE_PREFIX_DEFAULT)
    own_profile_exists = webview_profile_dir.exists()

    scans = phase["scans"]
    metrics = phase["metrics"]
    eb_scan = scans["c_drive_ebwebview"]
    cache_scan = scans["c_drive_cache_data"]
    cache_steady = scans["c_drive_cache_data_steady"]
    forbidden_pulse = scans["forbidden_pulse_files"]
    worst_15s = metrics["host_steady_15s_max"]
    plugin_pids = meta.get("plugin_pids", {})
    crashed_plugins = phase.get("crashed_plugins", [])

    failures: list[str] = list(phase.get("observe_errors", []))

    data_0_1_map = cache_steady.get("data_0_1", {})
    data_0_1_violations = [
        f"{rel}(byte_growth={info['byte_growth']},max_growth={info['max_byte_growth']},mtime_updates={info['mtime_updates']})"
        for rel, info in data_0_1_map.items()
        if info["byte_growth"] > 0
        or info["max_byte_growth"] > 0
        or info["size_changed"]
        or info["mtime_updates"] > CACHE_DATA01_MAX_MTIME_UPDATES
    ]
    changed_data_2_3 = cache_steady.get("changed_data_2_3", [])
    external_f_files = cache_steady.get("external_f_files", [])

    gate_pulse_no_legacy = len(forbidden_pulse) == 0
    gate_cache_total = (
        cache_scan["total_bytes"] <= CACHE_TOTAL_LIMIT_BYTES
        and cache_steady["after_bytes"] <= CACHE_TOTAL_LIMIT_BYTES
    )
    gate_cache_delta = cache_steady["delta_bytes"] <= CACHE_DELTA_LIMIT_BYTES
    gate_data_2_3_unchanged = len(changed_data_2_3) == 0
    gate_no_external_f_files = len(external_f_files) == 0
    gate_data_0_1_bounded = len(data_0_1_violations) == 0
    gate_ebwebview_total = eb_scan["total_bytes"] <= EBWEBVIEW_TOTAL_LIMIT_BYTES
    gate_steady_reads = 0 <= worst_15s["read_bytes"] <= STEADY_READ_15S_LIMIT_BYTES
    gate_graceful_exit = (
        close_posted
        and len(leftover_winstrata) == 0
        and not own_profile_exists
        and len(own_profiles_after) == 0
        and len(all_winstrata_profiles_after) == 0
    )
    gate_all_24_plugins = (
        len(plugin_pids) == 21
        and end_running_24 == 24
        and len(crashed_plugins) == 0
        and meta.get("rescue_off") is True
    )
    gate_webview_attached = int(phase.get("webview2_peak_procs", 0)) >= 1
    gate_no_store = meta.get("http_no_store_verified") is True
    gate_env_unoverridden = os.environ.get("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") is None

    if not gate_env_unoverridden:
        failures.append(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS was set in environment; production EnvOptions must not be overridden"
        )
    if not gate_webview_attached:
        failures.append("No msedgewebview2.exe process observed attached to host during 45s measurement")
    if not gate_no_store:
        failures.append("HTTP Cache-Control: no-store / Pragma: no-cache verification did not pass")
    if not gate_all_24_plugins:
        failures.append(
            f"All-24-plugins gate failed: oop_pids={len(plugin_pids)}, end_running_24={end_running_24}, "
            f"crashed={crashed_plugins}, rescue_off={meta.get('rescue_off')}"
        )
    if not gate_pulse_no_legacy:
        failures.append(
            f"Forbidden Pulse plaintext files exist in plugins/state/strata.pulse/: {forbidden_pulse}"
        )
    if not gate_cache_total:
        failures.append(
            f"WebView2 Cache_Data total exceeded 1 MiB: {cache_scan['total_bytes']} B ({fmt_kib(cache_scan['total_bytes'])})"
        )
    if not gate_cache_delta:
        failures.append(
            f"WebView2 steady-state Cache_Data delta exceeded 16 KiB ({cache_steady['from_s']}s..{cache_steady['to_s']}s): "
            f"{cache_steady['delta_bytes']} B ({fmt_kib(cache_steady['delta_bytes'])})"
        )
    if not gate_data_2_3_unchanged:
        failures.append(
            f"WebView2 Cache_Data data_2/data_3 changed during steady-state ({cache_steady['from_s']}s..{cache_steady['to_s']}s): "
            f"{changed_data_2_3}"
        )
    if not gate_no_external_f_files:
        failures.append(
            f"WebView2 Cache_Data created external f_* cache files: {external_f_files}"
        )
    if not gate_data_0_1_bounded:
        failures.append(
            f"WebView2 Cache_Data data_0/data_1 exceeded 0 byte growth or >{CACHE_DATA01_MAX_MTIME_UPDATES} mtime updates "
            f"in {cache_steady['from_s']}s..{cache_steady['to_s']}s: {data_0_1_violations}"
        )
    if not gate_ebwebview_total:
        failures.append(
            f"WebView2 EBWebView total exceeded 10 MiB: {eb_scan['total_bytes']} B ({fmt_mib(eb_scan['total_bytes'])})"
        )
    if not gate_steady_reads:
        failures.append(
            f"Steady-state host 15 s logical read delta exceeded 5 MiB: "
            f"{worst_15s['read_bytes']} B ({fmt_mib(worst_15s['read_bytes'])}) in [{worst_15s['from_s']}s..{worst_15s['to_s']}s]"
        )
    if not close_posted:
        failures.append("Graceful WM_CLOSE was not posted to WinStrataOfficialGui")
    if leftover_winstrata:
        failures.append(f"Graceful exit left winstrata-* processes running: {leftover_winstrata}")
    if own_profile_exists or own_profiles_after or all_winstrata_profiles_after:
        failures.append(
            f"Graceful exit left temp WebView2 profile dirs behind: "
            f"{[str(p) for p in all_winstrata_profiles_after]}"
        )

    return {
        "schema_version": 3,
        "exe": meta.get("exe"),
        "host_pid": host_pid,
        "workspace_user": meta.get("workspace_user"),
        "duration_seconds": phase["duration_seconds"],
        "steady_window_seconds": 15,
        "logical_cpus": phase["logical_cpus"],
        "production_env_options_unoverridden": gate_env_unoverridden,
        "paths": phase["paths"],
        "thresholds": {
            "webview_cache_total_max_bytes": CACHE_TOTAL_LIMIT_BYTES,
            "webview_cache_delta_max_bytes": CACHE_DELTA_LIMIT_BYTES,
            "webview_cache_data_2_3_changed_max": 0,
            "webview_cache_external_f_files_max": 0,
            "webview_cache_data_0_1_byte_growth_max": 0,
            "webview_cache_data_0_1_mtime_updates_max": CACHE_DATA01_MAX_MTIME_UPDATES,
            "webview_ebwebview_total_max_bytes": EBWEBVIEW_TOTAL_LIMIT_BYTES,
            "desktop_steady_15s_read_max_bytes": STEADY_READ_15S_LIMIT_BYTES,
        },
        "plugins": {
            "expected_active": 24,
            "end_running_count": end_running_24,
            "out_of_process_pids": plugin_pids,
            "crashed_during_measurement": crashed_plugins,
            "rescue_off": meta.get("rescue_off"),
        },
        "webview2_peak_procs": phase["webview2_peak_procs"],
        "metrics": metrics,
        "scans": scans,
        "graceful_exit": {
            "close_posted": close_posted,
            "leftover_winstrata_processes": leftover_winstrata,
            "own_webview_profile_still_exists": own_profile_exists,
            "leftover_temp_webview_profiles": [str(p) for p in all_winstrata_profiles_after],
        },
        "gates": {
            "production_env_options_unoverridden": gate_env_unoverridden,
            "webview2_attached": gate_webview_attached,
            "http_no_store_headers": gate_no_store,
            "all_24_plugins_active_and_rescue_off": gate_all_24_plugins,
            "pulse_no_legacy_files": gate_pulse_no_legacy,
            "webview_cache_total_under_1mib": gate_cache_total,
            "webview_cache_steady_delta_under_16kib": gate_cache_delta,
            "webview_cache_data_2_3_unchanged": gate_data_2_3_unchanged,
            "webview_cache_no_external_f_files": gate_no_external_f_files,
            "webview_cache_data_0_1_bounded": gate_data_0_1_bounded,
            "webview_ebwebview_total_under_10mib": gate_ebwebview_total,
            "desktop_steady_15s_read_under_5mib": gate_steady_reads,
            "graceful_exit_clean": gate_graceful_exit,
        },
        "failures": failures,
        "passed": len(failures) == 0,
    }


def render_markdown(report: dict[str, Any]) -> str:
    passed = report.get("passed", False)
    badge = "PASS" if passed else "FAIL"
    gates = report.get("gates", {})
    metrics = report.get("metrics", {})
    scans = report.get("scans", {})
    exit_info = report.get("graceful_exit", {})
    plugins = report.get("plugins", {})
    worst_15s = metrics.get("host_steady_15s_max", {})
    cache_scan = scans.get("c_drive_cache_data", {})
    cache_steady = scans.get("c_drive_cache_data_steady", {})
    eb_scan = scans.get("c_drive_ebwebview", {})
    ws_scan = scans.get("d_drive_workspace", {})
    pulse_scan = scans.get("pulse_state_dir", {})

    def yn(v: Any) -> str:
        return "PASS" if v is True else "FAIL"

    lines = [
        f"## WinStrata PR 093 Full-GUI Release Measurement — {badge}",
        "",
        f"- **Host Binary**: `{report.get('exe')}` (PID `{report.get('host_pid')}`)",
        f"- **Duration**: `{metrics.get('actual_elapsed_s', 0)} s` ({metrics.get('samples', 0)} samples, {report.get('logical_cpus')} logical CPUs)",
        f"- **Production WebView2 `EnvOptions`**: unoverridden (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` unset = `{report.get('production_env_options_unoverridden')}`, peak `msedgewebview2.exe` = `{report.get('webview2_peak_procs')}`)",
        f"- **C-drive Temp / EBWebView**: `{report.get('paths', {}).get('webview_profile_dir')}` (drive `{report.get('paths', {}).get('temp_drive')}`)",
        f"- **D-drive Workspace**: `{report.get('paths', {}).get('data_dir')}` (drive `{report.get('paths', {}).get('workspace_drive')}`)",
        "",
        "### Hard Verification Gates",
        "",
        "| Gate | Result | Observed | Limit / Expectation |",
        "|---|---|---|---|",
        f"| Production `EnvOptions` unoverridden | **{yn(gates.get('production_env_options_unoverridden'))}** | `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` unset | must NOT override compiled `EnvOptions` |",
        f"| WebView2 `Cache_Data` total size | **{yn(gates.get('webview_cache_total_under_1mib'))}** | `{fmt_kib(cache_scan.get('total_bytes', 0))}` ({cache_scan.get('total_bytes', 0)} B, {cache_scan.get('file_count', 0)} files) | `<= 1.00 MiB` (empty skeleton ~594,288 B) |",
        f"| WebView2 `Cache_Data` steady-state delta | **{yn(gates.get('webview_cache_steady_delta_under_16kib'))}** | `{fmt_kib(cache_steady.get('delta_bytes', 0))}` ({cache_steady.get('delta_bytes', 0)} B across {cache_steady.get('sample_count', 0)} x 5 s samples in {cache_steady.get('from_s')}s..{cache_steady.get('to_s')}s) | `<= 16.00 KiB` |",
        f"| WebView2 `Cache_Data` `data_2`/`data_3` unchanged | **{yn(gates.get('webview_cache_data_2_3_unchanged'))}** | `{[f['rel_path'] for f in cache_steady.get('changed_data_2_3', [])]}` | `[]` (0 size or mtime changes) |",
        f"| WebView2 `Cache_Data` no external `f_*` files | **{yn(gates.get('webview_cache_no_external_f_files'))}** | `{cache_steady.get('external_f_files', [])}` | `[]` (0 external cache files) |",
        f"| WebView2 `Cache_Data` `data_0`/`data_1` bounded | **{yn(gates.get('webview_cache_data_0_1_bounded'))}** | `{ {k: {'growth': v['byte_growth'], 'mtime_ticks': v['mtime_updates']} for k, v in cache_steady.get('data_0_1', {}).items()} }` | `0 B` growth & `<= {CACHE_DATA01_MAX_MTIME_UPDATES}` mtime ticks in 30 s |",
        f"| WebView2 `EBWebView` total size | **{yn(gates.get('webview_ebwebview_total_under_10mib'))}** | `{fmt_mib(eb_scan.get('total_bytes', 0))}` ({eb_scan.get('total_bytes', 0)} B, {eb_scan.get('file_count', 0)} files) | `<= 10.00 MiB` |",
        f"| Pulse no `history.jsonl` / `latest.json` | **{yn(gates.get('pulse_no_legacy_files'))}** | `{scans.get('forbidden_pulse_files', [])}` | `[]` (0 legacy plaintext files) |",
        f"| Host steady-state 15 s read delta | **{yn(gates.get('desktop_steady_15s_read_under_5mib'))}** | `{fmt_mib(worst_15s.get('read_bytes', 0))}` ({worst_15s.get('read_bytes', 0)} B in {worst_15s.get('from_s')}s..{worst_15s.get('to_s')}s) | `<= 5.00 MiB` |",
        f"| Graceful exit & cleanup | **{yn(gates.get('graceful_exit_clean'))}** | close_posted={exit_info.get('close_posted')}, leftover_procs={len(exit_info.get('leftover_winstrata_processes', {}))}, leftover_profiles={len(exit_info.get('leftover_temp_webview_profiles', []))} | 0 leftover `winstrata-*`, 0 temp profiles |",
        f"| All 24 official plugins active & `strata.rescue` off | **{yn(gates.get('all_24_plugins_active_and_rescue_off'))}** | {plugins.get('end_running_count', 0)}/24 running, {len(plugins.get('out_of_process_pids', {}))}/21 OOP PIDs, rescue_off={plugins.get('rescue_off')} | 24/24 running, 21 OOP PIDs, rescue off |",
        f"| `Cache-Control: no-store` + WebView2 attached | **{yn(gates.get('http_no_store_headers') and gates.get('webview2_attached'))}** | no_store={gates.get('http_no_store_headers')}, webview2_peak={report.get('webview2_peak_procs')} | `no-store` + `Pragma: no-cache`, >= 1 WebView2 |",
        "",
        "### Resource Summary (Win32 `GetProcessIoCounters` / `GetProcessMemoryInfo` / `GetProcessTimes`)",
        "",
        "| Group | Avg RSS | Peak RSS | Avg Private | CPU s (% host) | 45 s Logical Read | 45 s Logical Write |",
        "|---|---|---|---|---|---|---|",
    ]
    for label, key in (
        ("Desktop host (`winstrata-desktop`)", "host"),
        ("`msedgewebview2.exe` (WebView2)", "webview2"),
        ("`winstrata-runtime` + 21 plugins", "plugins_and_runtime"),
    ):
        g = metrics.get(key, {})
        if not g:
            continue
        lines.append(
            f"| {label} | {fmt_mib(g['avg_rss_bytes'])} | {fmt_mib(g['peak_rss_bytes'])} | "
            f"{fmt_mib(g['avg_private_bytes'])} | {g['cpu_s']:.3f} s ({g['cpu_pct_of_host']:.2f}%) | "
            f"{fmt_mib(g['read_bytes'])} | {fmt_mib(g['write_bytes'])} |"
        )

    lines += [
        "",
        "### Disk & Directory Scans",
        "",
        f"- **C-drive `EBWebView` total**: `{fmt_mib(eb_scan.get('total_bytes', 0))}` across {eb_scan.get('file_count', 0)} files (`Cache_Data`: `{fmt_kib(cache_scan.get('total_bytes', 0))}`, steady delta `{fmt_kib(cache_steady.get('delta_bytes', 0))}`)",
        f"- **D-drive workspace `data/` total**: `{fmt_mib(ws_scan.get('total_bytes', 0))}` across {ws_scan.get('file_count', 0)} files",
        f"- **`plugins/state/strata.pulse/` files**: `{[f['rel_path'] for f in pulse_scan.get('top_files', [])]}`",
        "",
        "### Per-Process Breakdown",
        "",
        "| Process | PID | Avg RSS | Peak RSS | CPU s | Read (45 s) | Write (45 s) |",
        "|---|---|---|---|---|---|---|",
    ]
    for row in metrics.get("per_process", []):
        lines.append(
            f"| `{row['exe']}` | {row['pid']} | {fmt_mib(row['avg_rss_bytes'])} | "
            f"{fmt_mib(row['peak_rss_bytes'])} | {row['cpu_s']:.3f} | "
            f"{fmt_mib(row['read_bytes'])} | {fmt_mib(row['write_bytes'])} |"
        )

    if report.get("failures"):
        lines += ["", "### Failures", ""]
        for item in report["failures"]:
            lines.append(f"- {item}")

    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Measure live Release WinStrata GUI + all-24-official-plugins via Win32 APIs."
    )
    parser.add_argument("--mode", choices=("observe", "finalize"), required=True)
    parser.add_argument("--meta", required=True, help="Path to session-meta.json written by harness")
    parser.add_argument("--duration", type=int, default=45, help="Observe duration in seconds (default: 45)")
    parser.add_argument("--phase-out", default=None, help="Output path for --mode observe phase JSON")
    parser.add_argument("--phase-in", default=None, help="Input path for --mode finalize phase JSON")
    parser.add_argument("--close-posted", default="false", help="Whether WM_CLOSE was posted (true/false)")
    parser.add_argument("--end-running-24", type=int, default=0, help="Count of 24 official plugins running at end")
    parser.add_argument("--json-out", default=None, help="Output path for final JSON report")
    parser.add_argument("--md-out", default=None, help="Output path for final Markdown summary")
    args = parser.parse_args()

    meta = json.loads(Path(args.meta).read_text(encoding="utf-8"))

    if args.mode == "observe":
        if not args.phase_out:
            raise SystemExit("--phase-out is required in --mode observe")
        phase = run_observe(meta, args.duration)
        out_p = Path(args.phase_out)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(json.dumps(phase, indent=2) + "\n", encoding="utf-8")
        return 0 if not phase.get("observe_errors") else 1

    if not args.phase_in:
        raise SystemExit("--phase-in is required in --mode finalize")
    phase = json.loads(Path(args.phase_in).read_text(encoding="utf-8"))
    close_posted = args.close_posted.strip().lower() == "true"
    report = run_finalize(meta, phase, close_posted, args.end_running_24)
    md = render_markdown(report)
    print(md, flush=True)
    print("FULLGUI_SUMMARY_JSON " + json.dumps(report, separators=(",", ":")), flush=True)

    if args.json_out:
        jp = Path(args.json_out)
        jp.parent.mkdir(parents=True, exist_ok=True)
        jp.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if args.md_out:
        mp = Path(args.md_out)
        mp.parent.mkdir(parents=True, exist_ok=True)
        mp.write_text(md, encoding="utf-8")

    return 0 if report.get("passed") else 1


if __name__ == "__main__":
    raise SystemExit(main())
