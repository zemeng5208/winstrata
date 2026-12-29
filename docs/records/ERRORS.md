# Global error register

[简体中文](../zh-CN/records/ERRORS.md) · [Open items](OPEN_ITEMS.md) · [Progress](STATUS.md) · [Index](../INDEX.md)

This is the global error register required by [AG-25](../standards/DOCUMENTATION.md#ag-25) and [AG-63](../../AGENTS.md#ag-63). [STATUS.md](STATUS.md) links here and is not a substitute. Module-owned errors are authoritative in the module file. Repository and CI errors below are authoritative here. Resolved errors stay in this history. Unknowns are written as unknown. This plan does not change product code.

ADR-001 still uses STATUS.md as the engineering record for progress and decisions. That decision does not replace this register.

## Index

| ID | State | Authority |
|---|---|---|
| ERR-000 | Resolved | This file |
| ERR-001 | Resolved | This file |
| ERR-002 | Resolved | [Toolchain](modules/toolchain.md#err-002) |
| ERR-003 | Resolved | [Kernel](modules/kernel.md#err-003) |
| ERR-004 | Resolved | This file |
| ERR-005 | Resolved | [Core](modules/core.md#err-005) |
| ERR-006 | Resolved | This file |
| ERR-007 | Resolved | [Kernel](modules/kernel.md#err-007) |
| ERR-008 | Resolved | [Kernel](modules/kernel.md#err-008) |
| ERR-061 | Fixed and retested locally | [Kernel](modules/kernel.md#err-061) |
| ERR-062 | Fixed and retested locally | [Kernel](modules/kernel.md#err-062) |
| ERR-063 | Fixed and retested locally | [Kernel](modules/kernel.md#err-063) |
| ERR-064 | Fixed and retested locally | [Kernel](modules/kernel.md#err-064) |
| ERR-065 | Fixed and retested locally | [Kernel](modules/kernel.md#err-065) |
| ERR-066 | Corrected and cross-checked, native evidence on PR | [Kernel](modules/kernel.md#err-066) |
| ERR-067 | Corrected and cross-checked, native evidence on PR | [Kernel](modules/kernel.md#err-067) |
| ERR-068 | Fixed and checked locally | [services](modules/services.md#err-068) |
| ERR-069 | Fixed and checked locally | [services](modules/services.md#err-069) |
| ERR-070 | Corrected, Windows evidence on PR | [services](modules/services.md#err-070) |
| ERR-071 | Fixed and checked locally | [desktop](modules/desktop.md#err-071) |
| ERR-072 | Fixed and checked locally | [desktop](modules/desktop.md#err-072) |
| ERR-073 | Fixed and checked locally | [strata-script](modules/strata-script.md#err-073) |
| ERR-074 | Corrected, native results on PR | [core](modules/core.md#err-074) |
| ERR-075 | Corrected, native results on PR | [desktop](modules/desktop.md#err-075) |
| ERR-076 | Corrected, native results on PR | [strata-script](modules/strata-script.md#err-076) |
| ERR-077 | Corrected, native results on PR | [strata-script](modules/strata-script.md#err-077) |
| ERR-078 | Passed on retry, cause unknown | [desktop](modules/desktop.md#err-078) |
| ERR-079 | Corrected, native results on PR | [desktop](modules/desktop.md#err-079) |
| ERR-085 | Corrected, native results on PR | [desktop](modules/desktop.md#err-085) |
| ERR-086 | Corrected, native results on PR | [desktop](modules/desktop.md#err-086) |
| ERR-091 | Windows client retested. Owner closure pending | [desktop](modules/desktop.md#err-091)<a id="err-091"></a> |
| ERR-092 | Retested in two themes. Owner closure pending | [desktop](modules/desktop.md#err-092)<a id="err-092"></a> |
| ERR-093 | Quick setup and seven plugin options retested. See ERR-098. Owner closure pending | [desktop](modules/desktop.md#err-093)<a id="err-093"></a> |
| ERR-094 | Windows GUI launch retested. Owner closure pending | [desktop](modules/desktop.md#err-094)<a id="err-094"></a> |
| ERR-095 | Workbench and isolated hosts retested. Owner closure pending | [strata-script](modules/strata-script.md#err-095)<a id="err-095"></a> |
| ERR-096 | 2026-12-12 09:23:26 UTC · Pausing while locked returned HTTP 400. Core and [client restart](CLIENT_061.md) confirmed pause and stop while locked. Owner closure pending | [core](modules/core.md#err-096)<a id="err-096"></a> |
| ERR-097 | Child process and client retested. Owner closure pending | [desktop](modules/desktop.md#err-097)<a id="err-097"></a> |
| ERR-098 | 2026-12-12 UTC · Windows error 32 at 09:43:29 on Net and 09:44:53 in history. Four runs of 30 Net cycles and short and sustained lock tests passed. [Client](CLIENT_061.md) reproduced 7 → 6 → 7 processes and a successful history transition. Owner closure pending | [core](modules/core.md#err-098)<a id="err-098"></a> |
| ERR-099 | Controlled test and two safe exits after reopening passed. Owner closure pending | [desktop](modules/desktop.md#err-099)<a id="err-099"></a> |
| ERR-100 | Both viewport widths retested. Owner closure pending | [desktop](modules/desktop.md#err-100)<a id="err-100"></a> |
| ERR-009 | Resolved | [Core](modules/core.md#err-009) |
| ERR-010 | Resolved | [Core](modules/core.md#err-010) |
| ERR-011 | Resolved | [Core](modules/core.md#err-011) |
| ERR-012 | Resolved | [Core](modules/core.md#err-012) |
| ERR-013 | Resolved | [Core](modules/core.md#err-013). Same defect as ERR-005. |
| ERR-014 | Resolved | [Core](modules/core.md#err-014) |
| ERR-015 | Resolved | [Protocols](modules/protocols.md#err-015) |
| ERR-016 | Resolved | [Core](modules/core.md#err-016) |
| ERR-017 | Resolved | [Services](modules/services.md#err-017) |
| ERR-018 | Resolved | [Core](modules/core.md#err-018) |
| ERR-019 | Resolved | This file |
| ERR-020 | Resolved | [Services plugin](modules/strata-services.md#err-020) |
| ERR-021 | Resolved | [Services plugin](modules/strata-services.md#err-021) |
| ERR-022 | Resolved | [StrataScript](modules/strata-script.md#err-022) |
| ERR-023 | Resolved | [Core](modules/core.md#err-023) |
| ERR-024 | Resolved | [StrataScript](modules/strata-script.md#err-024) |
| ERR-025 | Resolved | [StrataStorage](modules/strata-storage.md#err-025) |
| ERR-026 | Resolved | [Core](modules/core.md#err-026) |
| ERR-027 | Resolved | [Desktop](modules/desktop.md#err-027) |
| ERR-028 | Fixed on Win11 and the Server 2022 candidate | [Core](modules/core.md#err-028) |
| ERR-029 | Resolved | [Core](modules/core.md#err-029) |
| ERR-030 | Resolved | [Network plugin](modules/strata-net.md#err-030) |
| ERR-031 | Resolved | [Core](modules/core.md#err-031) |
| ERR-032 | Resolved | [Desktop](modules/desktop.md#err-032) |
| ERR-033 | Resolved | [Desktop](modules/desktop.md#err-033) |
| ERR-034 | Fixed on Win11 and the Server 2022 candidate | [Core](modules/core.md#err-034) |
| ERR-035 | Fixed on Win11 and the Server 2022 candidate | [Core](modules/core.md#err-035) |
| ERR-036 | Verified on Win11 and Server 2022 | [Core](modules/core.md#err-036) |
| ERR-101 | Corrected and retested locally | [This file](#err-101) |
| ERR-102 | WebView2 test locator corrected and retested | [This file](#err-102) |
| ERR-103 | Corrected empty-source assertions and retested | [Services plugin](modules/strata-services.md#err-103)<a id="err-103"></a> |
| ERR-104 | Handle lifetime corrected and retested on Windows | [Desktop](modules/desktop.md#err-104)<a id="err-104"></a> |
| ERR-105 | Tested on Linux and Windows Server 2022 | [Core and Pulse](modules/core.md#err-105)<a id="err-105"></a> |
| ERR-106 | Pause race corrected and retested on main | [Pulse](modules/core.md#err-106)<a id="err-106"></a> |
| ERR-107 | Desktop shutdown corrected and retested | [Desktop](modules/desktop.md#err-107)<a id="err-107"></a> |
| ERR-108 | Test directory allocation fixed and retested on Linux and Windows | [Pulse](modules/core.md#err-108)<a id="err-108"></a> |
| ERR-109 | Passed on the same commit, cause unknown | [StrataNet](modules/strata-net.md#err-109)<a id="err-109"></a> |
| ERR-110 | Short-batch assertion fixed. Separate sampling delay in ERR-112 | [Pulse](modules/core.md#err-110)<a id="err-110"></a> |
| ERR-111 | Both protected starts passed the original deadlines under concurrency | [Pulse](modules/core.md#err-111)<a id="err-111"></a> |
| ERR-112 | Linux sensor delay corrected. Two real scans checked | [Pulse](modules/core.md#err-112)<a id="err-112"></a> |
| ERR-113 | Fresh Linux setup could not open the state directory. Default and custom paths retested | [Desktop](modules/desktop.md#err-113)<a id="err-113"></a> |
| ERR-114 | Temperature card clipping corrected and retested at six widths | [Desktop](modules/desktop.md#err-114)<a id="err-114"></a> |
| ERR-115 | WebView2 probe retested against the memory router | [Desktop](modules/desktop.md#err-115)<a id="err-115"></a> |
| ERR-116 | Windows asset audit retested with system tar | [Desktop](modules/desktop.md#err-116)<a id="err-116"></a> |
| ERR-117 | The Linux benchmark stopped before sampling on an unsupported watcher | [Core](modules/core.md#err-117)<a id="err-117"></a> |
| ERR-118 | Shared search skipped later records and could include excluded paths. Native checks passed | [Core](modules/core.md#err-118)<a id="err-118"></a> |
| ERR-119 | Encrypted paging fixture corrected and retested on both hosts | [Desktop](modules/desktop.md#err-119)<a id="err-119"></a> |
| ERR-120 | Both time inputs fit at 14 widths on each host | [Desktop](modules/desktop.md#err-120)<a id="err-120"></a> |
| ERR-121 | Compact window menu retested on both hosts | [Desktop](modules/desktop.md#err-121)<a id="err-121"></a> |
| ERR-122 | Cross-kind and ambiguous device joins prevented in native and GUI retests | [Core](modules/core.md#err-122)<a id="err-122"></a> |
| ERR-123 | Fractional seconds stayed intact on both hosts | [Desktop](modules/desktop.md#err-123)<a id="err-123"></a> |
| ERR-124 | Live charts clear when idle or unavailable and resume after recovery | [Desktop](modules/desktop.md#err-124)<a id="err-124"></a> |
| ERR-125 | Consent boundary verified on both hosts | [Core](modules/core.md#err-125)<a id="err-125"></a> |
| ERR-126 | Bounded suspension, retry and recovery verified on both hosts | [Core](modules/core.md#err-126)<a id="err-126"></a> |
| ERR-127 | Draining before scope change and deselection verified on both hosts | [Desktop](modules/desktop.md#err-127)<a id="err-127"></a> |
| ERR-128 | Original stop assertion passed plus twelve additional runs per target | [Core](modules/core.md#err-128)<a id="err-128"></a> |
| ERR-129 | Large-vault writer fix passed the original no-loss test | [Core](modules/core.md#err-129)<a id="err-129"></a> |
| ERR-130 | Separate test locators, both hosts passed | [Core](modules/core.md#err-130)<a id="err-130"></a> |
| ERR-131 | 078 candidate and main passed for this fix, see ERR-138 through 141 | [Core](modules/core.md#err-131)<a id="err-131"></a> |
| ERR-132 | Isolated Windows diagnostic passes with explicit UTF-8 | [This file](#err-132) |
| ERR-133 | Both hosts passed with actual market activation | [Desktop](modules/desktop.md#err-133)<a id="err-133"></a> |
| ERR-134 | Market wrapping passed on both targets | [Desktop](modules/desktop.md#err-134)<a id="err-134"></a> |
| ERR-135 | Six busy-file checks passed with the correct locator | [Desktop](modules/desktop.md#err-135)<a id="err-135"></a> |
| ERR-136 | Text-only guidance passed visual review and line bounds | [Desktop](modules/desktop.md#err-136)<a id="err-136"></a> |
| ERR-137 | Idle checks start from authentication, native retests passed | [Core](modules/core.md#err-137)<a id="err-137"></a> |
| ERR-138 | Late Process checkpoint, candidate and merged main passed on both targets | [Core](modules/core.md#err-138)<a id="err-138"></a> |
| ERR-139 | Stale Services count at pause, candidate and merged main passed on both targets | [Services](modules/strata-services.md#err-139)<a id="err-139"></a> |
| ERR-140 | Stale Startup count at pause, candidate and merged main passed on both targets | [Startup](modules/strata-startup.md#err-140)<a id="err-140"></a> |
| ERR-141 | Host accepted a negative reply, candidate and merged main passed on both targets | [Core](modules/core.md#err-141)<a id="err-141"></a> |
| ERR-142 | Alert icon column restored, both hosts passed title checks | [Desktop](modules/desktop.md#err-142)<a id="err-142"></a> |
| ERR-143 | Reused SVGs passed on all 24 tiles on both hosts | [Desktop](modules/desktop.md#err-143)<a id="err-143"></a> |
| ERR-144 | Host shutdown skipped final sample checkpoints, candidate and merged main passed on both targets | [Core](modules/core.md#err-144)<a id="err-144"></a> |
| ERR-145 | First shutdown fix failed to compile, builds and host reopen now pass on both targets | [Core](modules/core.md#err-145)<a id="err-145"></a> |
| ERR-146 | Concurrent sampler tests collided in a temporary directory, four rounds passed per target | [Core](modules/core.md#err-146)<a id="err-146"></a> |
| ERR-147 | 088, 090 and 091 passed on retest. First attachment timed out on 095. Client checks remain open | [Desktop](modules/desktop.md#err-147)<a id="err-147"></a> |
| ERR-148 | First authenticated state missed its 10 s deadline after Windows attachment, candidate and main passed, client cold start open | [Desktop](modules/desktop.md#err-148)<a id="err-148"></a> |
| ERR-149 | Windows Budget tests collided at directory creation. Budget and Script fixed and retested | [Core](modules/core.md#err-149)<a id="err-149"></a> |
| ERR-150 | Windows Startup did not reach three samples before the host shutdown test deadline. candidate and merged main passed on both targets | [Startup](modules/strata-startup.md#err-150)<a id="err-150"></a> |
| ERR-151 | Linux child excluded authorized programs in the user's home. Fixed and retested | [Apps](modules/strata-apps.md#err-151)<a id="err-151"></a> |
| ERR-152 | Shared view kept stale results after provider exit. Fixed and retested on both platforms | [Apps](modules/strata-apps.md#err-152)<a id="err-152"></a> |
| ERR-153 | Shared view could present fallback length as allocation. Report handle measurement or unknown | [Apps](modules/strata-apps.md#err-153)<a id="err-153"></a> |
| ERR-154 | Shared view used English plurals for a single item. Fixed and retested on both hosts | [Desktop](modules/desktop.md#err-154)<a id="err-154"></a> |
| ERR-155 | 083 live query acknowledged a paused session. Fixed and retested on both hosts | [Core](modules/core.md#err-155)<a id="err-155"></a> |
| ERR-156 | Post-081 policy could not verify concurrent PR #90 against the new base. Original job passed after the parallel PR closed | [This file](#err-156) |
| ERR-157 | Isolated UI probe lost the digit escape. Literal range matches on both targets | [Desktop](modules/desktop.md#err-157)<a id="err-157"></a> |
| ERR-158 | Telemetry tables and actions exceeded narrow windows. Shared wrapping passed both targets | [Desktop](modules/desktop.md#err-158)<a id="err-158"></a> |
| ERR-159 | Standalone GUI rerun omitted a script. Both targets passed with both inputs restored | [Desktop](modules/desktop.md#err-159)<a id="err-159"></a> |
| ERR-160 | 084 fixed missing first readings on resume. Candidate and main passed | [Desktop](modules/desktop.md#err-160)<a id="err-160"></a> |
| ERR-161 | 084 discovery passed on repeat, candidate and main. Retain startup tracking | [Desktop](modules/desktop.md#err-161)<a id="err-161"></a> |
| ERR-162 | 085 picker round trip verified on candidate and main | [Desktop](modules/desktop.md#err-162)<a id="err-162"></a> |
| ERR-163 | 085 sample wait and service configuration reads verified on candidate and main | [Core](modules/core.md#err-163)<a id="err-163"></a> |
| ERR-164 | 085 late page invalidating a newer graph verified on candidate and main | [StrataDependency](modules/strata-dependency.md#err-164)<a id="err-164"></a> |
| ERR-165 | 085 scope denial verified on candidate and main | [StrataDependency](modules/strata-dependency.md#err-165)<a id="err-165"></a> |
| ERR-166 | 085 Windows short-name precedence verified on candidate and main | [StrataDependency](modules/strata-dependency.md#err-166)<a id="err-166"></a> |
| ERR-167 | 085 branch prefix corrected for #95 under the original policy verified on candidate and main | [This file](#err-167) |
| ERR-168 | 086 equal provider PIDs returned 400 on denial. Restored 403, both targets passed, candidate and main each passed 55/55 | [Desktop](modules/desktop.md#err-168)<a id="err-168"></a> |
| ERR-169 | Reselecting Dependency revives a page on 085 main on both systems. 086 retested on both systems, candidate and main each passed 55/55 | [Core](modules/core.md#err-169)<a id="err-169"></a> |
| ERR-170 | 086 invalid offset clears another reader’s graph. Both retests passed, candidate and main each passed 55/55 | [Core](modules/core.md#err-170)<a id="err-170"></a> |
| ERR-171 | 087 unavailable settings reported accurately. Corresponding candidate and main checks passed | [StrataSecurity](modules/strata-security.md#err-171)<a id="err-171"></a> |
| ERR-172 | 087 independent checks survive Process changes. Corresponding candidate and main checks passed | [Core](modules/core.md#err-172)<a id="err-172"></a> |
| ERR-173 | 087 Windows concurrent test looked for the next action before readiness. Both retests passed with the original deadline | [Desktop](modules/desktop.md#err-173)<a id="err-173"></a> |
| ERR-174 | WebView2 profile left on 087 main. Targeted 088 checks passed. The revised candidate and main passed | [Desktop](modules/desktop.md#err-174)<a id="err-174"></a> |
| ERR-175 | 087 main Ubuntu font download exhausted job budget. Same commit and deadline passed on rerun | [Desktop](modules/desktop.md#err-175)<a id="err-175"></a> |
| ERR-176 | 088 graph failure did not recur on the revised candidate or main. Original cause unknown. Client retest open | [Core](modules/core.md#err-176)<a id="err-176"></a> |
| ERR-177 | 088 test executable busy. Targeted checks passed on both systems. The revised candidate and main passed | [StrataApps](modules/strata-apps.md#err-177)<a id="err-177"></a> |
| ERR-178 | 088 repeat button corrected. 28 groups passed on four hosts | [Desktop](modules/desktop.md#err-178)<a id="err-178"></a> |
| ERR-179 | 088 service enumeration grows strictly. Real small-buffer checks passed. The revised candidate and main passed | [StrataServices](modules/strata-services.md#err-179)<a id="err-179"></a> |
| ERR-180 | 088 single-request ordering confirmed. Four-reader cold and subsequent checks passed. The revised candidate and main passed | [Desktop](modules/desktop.md#err-180)<a id="err-180"></a> |
| ERR-181 | 090 preview test skipped desktop activation. Both targets passed after the fixture fix | [Desktop](modules/desktop.md#err-181)<a id="err-181"></a> |
| ERR-182 | 090 reader fixture attempted encryption after writing a baseline. Both targets passed with the corrected order | [Desktop](modules/desktop.md#err-182)<a id="err-182"></a> |
| ERR-183 | 091 Core disk module name collision fixed and verified on candidate and main | [Core](modules/core.md#err-183)<a id="err-183"></a> |
| ERR-184 | 091 Disk and Storage overflow, chart warning and remount fixes verified on candidate and main | [Desktop](modules/desktop.md#err-184)<a id="err-184"></a> |
| ERR-185 | The ownership and import corrections passed both workspaces · [092 retest](STATUS.md#post-092) | [Core](modules/core.md#err-185)<a id="err-185"></a> |
| ERR-186 | The first-read timeout passed after the wakeup and checkpoint changes. File timings on the original failing machine remain unknown · [092 retest](STATUS.md#post-092) | [StrataApps](modules/strata-apps.md#err-186)<a id="err-186"></a> |
| ERR-187 | 092 in-memory route probes check destination headings. GUI and privacy retest passed 10/10 | [Desktop](modules/desktop.md#err-187)<a id="err-187"></a> |
| ERR-188 | Nine full Windows phases passed with high-resolution elapsed intervals | [Core](modules/core.md#err-188)<a id="err-188"></a> |
| ERR-189 | The Windows cold paired read passed with the original deadline following the task scan fix · [092 retest](STATUS.md#post-092) | [Core](modules/core.md#err-189)<a id="err-189"></a> |
| ERR-190 | The Windows Security first read passed both retests. The cause of the individual failure is unknown · [092 retest](STATUS.md#post-092) | [Desktop](modules/desktop.md#err-190)<a id="err-190"></a> |
| ERR-191 | Restored full dependency row capacity, both targets passed | [StrataDependency](modules/strata-dependency.md#err-191)<a id="err-191"></a> |
| ERR-192 | Late-reader freshness fixed. Both targets passed in both orders | [Core](modules/core.md#err-192)<a id="err-192"></a> |
| ERR-193 | First-page cleanup checks passed for partial transfers, replies and the host cursor · [092 retest](STATUS.md#post-092) | [Core](modules/core.md#err-193)<a id="err-193"></a> |
| ERR-194 | Linux missing RSS gap accounted for. Three regressions passed | [Core](modules/core.md#err-194)<a id="err-194"></a> |
| ERR-195 | Network page missed a paused host with manual refresh; access-bound retest passed 2/2 (`51916446640`) · [092 retest](STATUS.md#post-092) | [Desktop](modules/desktop.md#err-195)<a id="err-195"></a> |
| ERR-196 | WebView2 C-drive HTTP & GPU disk cache storm (`650.449 MB` logical / `481.22 MB` concurrent volume writes in `156.27 s`) · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-196)<a id="err-196"></a> |
| ERR-197 | `strata.pulse` redundant plaintext `history.jsonl` (+`2.49 MB`, ~`1.46 GB/day`) + `latest.json` D-drive writes · [093 candidate and main](STATUS.md#post-093) passed | [Core](modules/core.md#err-197)<a id="err-197"></a> |
| ERR-198 | `Core::markers()` replayed `journal.wsj` on every 2 s `/state` poll (`258.713 MB` reads / `14.578 s` CPU) · [093 candidate and main](STATUS.md#post-093) passed | [Core](modules/core.md#err-198)<a id="err-198"></a> |
| ERR-199 | Only 13/25 official plugins wired in GUI (11 non-rescue locked out) & missing hot-reload action · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-199)<a id="err-199"></a> |
| ERR-200 | Headless-only validation blind spot (`all_live.rs` without WebView2) & missing `official_gui.rs` assertions (AG-60 PR queued for `TESTING.md`) · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-200)<a id="err-200"></a> |
| ERR-201 | Marker fixture submitted duplicate segment IDs · [093 candidate and main](STATUS.md#post-093) passed | [Core](modules/core.md#err-201)<a id="err-201"></a> |
| ERR-202 | Pulse pause test read an obsolete file · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-202)<a id="err-202"></a> |
| ERR-203 | Invalid WebView2 environment options · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-203)<a id="err-203"></a> |
| ERR-204 | Window tests could observe the previous attachment · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-204)<a id="err-204"></a> |
| ERR-205 | The market probe looked for Rescue in the wrong control · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-205)<a id="err-205"></a> |
| ERR-206 | Linux live query rejected a cached temperature · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-206)<a id="err-206"></a> |
| ERR-207 | The plugin page lost the process monitoring link label · [093 candidate and main](STATUS.md#post-093) passed | [Desktop](modules/desktop.md#err-207)<a id="err-207"></a> |
| ERR-208 | Duplicate ERR-201 anchor in the Core register | [Core](modules/core.md#err-208)<a id="err-208"></a> |
| ERR-209 | File meter counted a declined fast I/O attempt | [Desktop](modules/desktop.md#err-209)<a id="err-209"></a> |
| ERR-210 | Invalid measurement workflow during insertion of the Windows toolchain step | [Desktop](modules/desktop.md#err-210)<a id="err-210"></a> |
| ERR-211 | Two Windows file event sessions reported the same writes · single session verified | [Desktop](modules/desktop.md#err-211)<a id="err-211"></a> |
| ERR-212 | Dependency activity returned unavailable on Windows during 094 validation · unchanged rerun passed, cause unknown | [Desktop](modules/desktop.md#err-212)<a id="err-212"></a> |
| ERR-213 | GitHub hostname resolution failed before checkout · unchanged retry passed | [Desktop](modules/desktop.md#err-213)<a id="err-213"></a> |
| ERR-214 | Dashboard fallback bars and Chinese loss text suggested unmeasured values · corrected in 095 | [Desktop](modules/desktop.md#err-214)<a id="err-214"></a> |
| ERR-215 | Additional bilingual audit expected identical acronyms · corrected and retested | [Desktop](modules/desktop.md#err-215)<a id="err-215"></a> |
| ERR-216 | Fast tray reopen retained the previous WebView2 profile in an isolated trial · follow-up in U07-A | [Desktop](modules/desktop.md#err-216)<a id="err-216"></a> |
| ERR-217 | Dashboard navigation probe checked the address bar for a memory route · retested | [Desktop](modules/desktop.md#err-217)<a id="err-217"></a> |
| ERR-218 | Host reads exceed 5 MiB in 15 seconds during a one-hour run · candidate and main retested | [Desktop](modules/desktop.md#err-218)<a id="err-218"></a> |
| ERR-219 | Unreadable aggregate counters could be replaced with defaults · open | [StrataNet](modules/strata-net.md#err-219)<a id="err-219"></a> |
| ERR-220 | First topology request could supply unverified fields to the saved policy · open | [StrataNet](modules/strata-net.md#err-220)<a id="err-220"></a> |
| ERR-221 | Windows Security privacy flow received no paired result · open | [Desktop](modules/desktop.md#err-221)<a id="err-221"></a> |
| ERR-222 | Disk diagnostic counts paging copies in the direct control and misses the file key | [Desktop](modules/desktop.md#err-222)<a id="err-222"></a> |
| ERR-223 | Network requests could override the selected interfaces or retain an older scope | [strata-net](modules/strata-net.md#err-223)<a id="err-223"></a> |
| ERR-224 | The first network batching pilot could drop the last counts on desktop exit | [strata-net](modules/strata-net.md#err-224)<a id="err-224"></a> |
| ERR-225 | An observation of a workspace file failed in the optional churn sampler | [Desktop](modules/desktop.md#err-225)<a id="err-225"></a> |
| ERR-226 | Network actions extend past the content column at 834 px | [Desktop](modules/desktop.md#err-226)<a id="err-226"></a> |
| ERR-227 | Network response details overflow a narrow screen | [Desktop](modules/desktop.md#err-227)<a id="err-227"></a> |
| ERR-228 | The exit probe queried the network plugin after its session had already stopped | [Desktop](modules/desktop.md#err-228)<a id="err-228"></a> |
| ERR-229 | The new Pulse bulk round trip expected insertion order for ties | [core](modules/core.md#err-229)<a id="err-229"></a> |
| ERR-230 | Cold-scan measurement referenced the source file name instead of its module | [strata-startup](modules/strata-startup.md#err-230)<a id="err-230"></a> |
| ERR-231 | Two Net runtimes could race while publishing the same counters | [strata-net](modules/strata-net.md#err-231)<a id="err-231"></a> |
| ERR-232 | Plan 096 was added to the expected order but the fixed count still covered only 000–095 | [Desktop](modules/desktop.md#err-232)<a id="err-232"></a> |
| ERR-233 | Two Windows write requests lack completion events | [Desktop](modules/desktop.md#err-233)<a id="err-233"></a> |
| ERR-234 | The first cross-consumer Services and Startup request failed on Windows | [Desktop](modules/desktop.md#err-234)<a id="err-234"></a> |
| ERR-235 | Navigation could mount a new page twice, requesting two network samples | [Desktop](modules/desktop.md#err-235)<a id="err-235"></a> |
| ERR-236 | WebView2 attached after the existing ten-second limit | [Desktop](modules/desktop.md#err-236)<a id="err-236"></a> |
| ERR-237 | WebView2 process outlived the original profile cleanup budget | [Desktop](modules/desktop.md#err-237)<a id="err-237"></a> |
| ERR-238 | Test-only ErrorKind import failed a strict Pulse build | [core](modules/core.md#err-238)<a id="err-238"></a> |
| ERR-239 | The Ubuntu market check did not find the browser page | [Desktop](modules/desktop.md#err-239)<a id="err-239"></a> |
| ERR-240 | A network scope update restarted the Pulse process | [Desktop](modules/desktop.md#err-240)<a id="err-240"></a> |
| ERR-241 | The one-hour observation lost sight of a monitored process | [Desktop](modules/desktop.md#err-241)<a id="err-241"></a> |
| ERR-242 | Comparing two moving pages hid the first measurement after retry | [Desktop](modules/desktop.md#err-242)<a id="err-242"></a> |
| ERR-243 | The next official window inherited the previous attachment flag | [Desktop](modules/desktop.md#err-243)<a id="err-243"></a> |
| ERR-244 | Ubuntu services privacy verification was interrupted during font setup | [Desktop](modules/desktop.md#err-244)<a id="err-244"></a> |
| ERR-245 | Pulse reported an older commit after a compatibility file failure | [core](modules/core.md#err-245)<a id="err-245"></a> |
| ERR-246 | Closing during WebView2 startup left an owned profile in use | [Desktop](modules/desktop.md#err-246)<a id="err-246"></a> |
| ERR-247 | Apps isolation check missed the surviving PID past the 8 s idle auto-lock | [StrataApps](modules/strata-apps.md#err-247)<a id="err-247"></a> |
| ERR-248 | A status read cleared the interval preview | [Desktop](modules/desktop.md#err-248)<a id="err-248"></a> |
| ERR-249 | A pending controller could attach during tray restore | [Desktop](modules/desktop.md#err-249)<a id="err-249"></a> |
| ERR-250 | An unsupported host accepted the tray release setting | [Desktop](modules/desktop.md#err-250)<a id="err-250"></a> |
| ERR-251 | Policy preview blocked the build and did not compare complete events | [core](modules/core.md#err-251)<a id="err-251"></a> |
| ERR-252 | Windows denied authorized archive objects after recording | [core](modules/core.md#err-252)<a id="err-252"></a> |
| ERR-253 | Linux archive rejection lost its HTTP response | [Desktop](modules/desktop.md#err-253)<a id="err-253"></a> |
| ERR-254 | The workspace path did not fit in Settings | [Desktop](modules/desktop.md#err-254)<a id="err-254"></a> |
| ERR-255 | Twenty-five preview events exceeded the byte budget on Windows | [core](modules/core.md#err-255)<a id="err-255"></a> |
| ERR-256 | Existing search omits an authorized archive on Windows | [core](modules/core.md#err-256)<a id="err-256"></a> |
| ERR-257 | Policy controls overflow narrow settings views | [Desktop](modules/desktop.md#err-257)<a id="err-257"></a> |
| ERR-258 | Application archive date inputs are clipped | [Desktop](modules/desktop.md#err-258)<a id="err-258"></a> |
| ERR-259 | Hosted tab probe stops after the initial page | [Desktop](modules/desktop.md#err-259)<a id="err-259"></a> |
| ERR-260 | Policy view clears an edited draft when hidden | [Desktop](modules/desktop.md#err-260)<a id="err-260"></a> |
| ERR-037 | Resolved on merged main | [This file](#err-037) |
| ERR-038 | Resolved in the 033 host acceptance test | [StrataTrust](modules/strata-trust.md#err-038) |
| ERR-039 | Fixed and retested on Windows 11 | [Shared storage](modules/core.md#err-039) |
| ERR-040 | Fixed and retested on Windows 11 | [StrataTrust](modules/strata-trust.md#err-040) |
| ERR-041 | Corrected test fixture and retested | [Core](modules/core.md#err-041) |
| ERR-042 | Resolved on Windows and Linux | [Core](modules/core.md#err-042) |
| ERR-043 | Resolved and retested through the normal host | [StrataTrust](modules/strata-trust.md#err-043) |
| ERR-044 | Cancellation race fixed, eight consecutive Windows 11 host runs passed | [StrataTrust](modules/strata-trust.md#err-044) |
| ERR-045 | Key rotation after a committed segment cleanup fixed and retested | [Core](modules/core.md#err-045) |
| ERR-046 | Parallel test directory collision fixed and retested | [StrataTrust](modules/strata-trust.md#err-046) |
| ERR-047 | Fixed and retested on 059, Linux host | [desktop](modules/desktop.md#err-047) |
| ERR-048 | Fixed and retested on 059, Linux host | [core](modules/core.md#err-048) |
| ERR-049 | Fixed and retested on 059, Linux host | [core](modules/core.md#err-049) |
| ERR-050 | Fixed and retested on 059, Linux host | [core](modules/core.md#err-050) |
| ERR-051 | Fixed and retested on 059, Linux host | [core](modules/core.md#err-051) |
| ERR-052 | Fixed and retested on 059, Linux host | [desktop](modules/desktop.md#err-052) |
| ERR-053 | Fixed and retested on 059, Linux host | [desktop](modules/desktop.md#err-053) |
| ERR-054 | Fixed and retested on 059, Linux host | [desktop](modules/desktop.md#err-054) |
| ERR-055 | Fixed and retested on 059, Linux host | [core](modules/core.md#err-055) |
| ERR-056 | Fixed and retested on 059, Linux host | [core](modules/core.md#err-056) |
| ERR-057 | Fixed and retested on 059, Linux host | [desktop](modules/desktop.md#err-057) |
| ERR-058 | Fixed and retested on Linux | [Core](modules/core.md#err-058) |
| ERR-059 | Corrected fixture and retested on Linux | [StrataTrust](modules/strata-trust.md#err-059) |
| ERR-060 | Fixed and retested locally | [Core](modules/core.md#err-060) |
| ERR-080 | Retested on Linux and Windows Server 2022 | [StrataDependency](modules/strata-dependency.md#err-080) |
| ERR-081 | Retested on Linux and Windows Server 2022 | [StrataDependency](modules/strata-dependency.md#err-081) |
| ERR-082 | Retested on Linux and Windows Server 2022 | [StrataDependency](modules/strata-dependency.md#err-082) |
| ERR-083 | Retested on Linux and Windows Server 2022 | [StrataDependency](modules/strata-dependency.md#err-083) |
| ERR-084 | Retested on Linux and Windows Server 2022 | [StrataDependency](modules/strata-dependency.md#err-084) |
| ERR-087 | Retested on Linux and Windows Server 2022 | [StrataDependency](modules/strata-dependency.md#err-087) |
| ERR-088 | Fixed and retested locally | [StrataDependency](modules/strata-dependency.md#err-088) |
| ERR-089 | Fixed and retested locally | [StrataDependency](modules/strata-dependency.md#err-089) |
| ERR-090 | Fixed and retested locally | [StrataHealth](modules/strata-health.md#err-090) |

[`plugins/strata-storage`](modules/strata-storage.md) records [ERR-025](modules/strata-storage.md#err-025), resolved only for head `2b4a20271a626607cdff60f1b97db62de930cda7` and Windows job 140822369803. [OI-058](OPEN_ITEMS.md#oi-058) is closed only for that same head and job. Job 140803723177 does not close it. A later head does not inherit either close. `plugins/strata-script` has [ERR-024](modules/strata-script.md#err-024) resolved for the Windows retest on head `a4f2edd6efd32a504723664f037677f294279592`, job 140790098053. [ERR-022](modules/strata-script.md#err-022) stays resolved. The Windows AppContainer gap is [OI-045](OPEN_ITEMS.md#oi-045), not an error. [ERR-020](modules/strata-services.md#err-020) and [ERR-021](modules/strata-services.md#err-021) belong to `strata.services`.

`plugins/strata-tag` has no open error. [OI-055](OPEN_ITEMS.md#oi-055) is closed only for head `a4f2edd6efd32a504723664f037677f294279592` and Windows job 140790098053. That close is not a writing-host pass beyond that job, and it is not a waiver. [OI-054](OPEN_ITEMS.md#oi-054) and [OI-056](OPEN_ITEMS.md#oi-056) stay open. Plan 028 keeps OI-052 and OI-053. This file does not rewrite them. [ERR-021](modules/strata-services.md#err-021) stays with services.

Plan 028 keeps its module register at [Filter plugin](modules/strata-filter.md). That file records no error yet. [OI-052](OPEN_ITEMS.md#oi-052) is closed for the Windows Server 2022 job on `bc009ea2ee3481ae8a9fea295c246380249cd32a`. [OI-053](OPEN_ITEMS.md#oi-053) remains the Windows page gap. Neither is an error id.

Plan 023 keeps its module register at [Startup plugin](modules/strata-startup.md). 079 adds [ERR-140](modules/strata-startup.md#err-140). [OI-049](OPEN_ITEMS.md#oi-049) is the Windows startup gap and is not an error id.

Plan 031 keeps its module register at [Network plugin](modules/strata-net.md). It records [ERR-030](modules/strata-net.md#err-030) (resolved on `fc75e7e80abd5602e222fc4a7738536ccd759b3b` in Linux job `141355286531` and Windows job `141355286845`). [OI-017](OPEN_ITEMS.md#oi-017), [OI-025](OPEN_ITEMS.md#oi-025), [OI-034](OPEN_ITEMS.md#oi-034), and [E2E-04](OPEN_ITEMS.md#e2e-04) track remaining network verification and design decisions rather than defect ids.

Plan 032 keeps its module register at [Disk plugin](modules/strata-disk.md). No unresolved `strata.disk` defect is open; during PR 032 Windows integration testing, [ERR-031](modules/core.md#err-031) (a Windows `Anchor::open_child` `PrivateAccess` early-drop causing `os error 1305`) was discovered and resolved in Core before PR submission. See the [Core register](modules/core.md#err-028) for the subsequent plan 058 Windows retest.

ERR-005 is the Windows process-exit failure on main `a2471d5fc13f0a307ee39d2629c454aea4537809`. ERR-013 names the same defect. Plan 052 is the designated fix and is merged as `004974215e239f96160b47d3eef40a84c316e802`. Windows workspace checks on that commit passed. Plan 051 does not implement the fix.

<a id="err-000"></a>

## ERR-000

- Error ID: ERR-000
- Discovery time: 2026-11-27. A clock time was not recorded.
- Related PR: repository setup, before plan 000 merged
- Environment: GitHub HTTPS push of a development branch
- Reproduction method: push the development branch over HTTPS
- Evidence: GitHub returned HTTP 403. No personal-account installation covered the repository. After the owner configured it, one development-branch dry-run succeeded.
- Root cause: the integration had no installation covering the repository
- Impact: development-branch push was denied
- Fix plan: owner configuration. Done.
- Retest result: the dry-run push succeeded
- Current state: resolved

<a id="err-001"></a>

## ERR-001

- Error ID: ERR-001
- Discovery time: 2026-11-27. A clock time was not recorded.
- Related PR: repository protection, before the ruleset was active
- Environment: GitHub ruleset API
- Reproduction method: create the protection ruleset through the integration
- Evidence: GitHub returned HTTP 403. The owner saved [Protect main](https://github.com/zemeng5208/winstrata/rules/28217627). Reading the branch, rulesets, and effective rules confirmed enforcement. The integration still lacks the settings permission.
- Root cause: the integration was not allowed to create the ruleset
- Impact: automated ruleset creation failed. Protection was then saved by the owner.
- Fix plan: owner saved the ruleset. Done. The missing settings permission remains a recorded limit of the integration, not an open product defect.
- Retest result: effective rules showed the ruleset active
- Current state: resolved

<a id="err-004"></a>

## ERR-004

- Error ID: ERR-004
- Discovery time: 2026-11-27, during plan 003 merge
- Related PR: GitHub PR #4, plan 003
- Environment: GitHub Actions merge policy and branch protection on main
- Reproduction method: merge plan 003 while only Workspace checks was required and the strict latest-base rule was off
- Evidence: [PR 003 policy failure](https://github.com/zemeng5208/winstrata/actions/runs/45964752411). [PR 003 main CI](https://github.com/zemeng5208/winstrata/actions/runs/45965182726). Plan 004 head `1788410` passed both checks. [PR 004 policy success](https://github.com/zemeng5208/winstrata/actions/runs/45968732577). [Effective rules](https://api.github.com/repos/zemeng5208/winstrata/rules/branches/main).
- Root cause: the required checks and the latest-base rule were not yet the rules that later blocked a failed policy status
- Impact: plan 003 merged with a failed policy status
- Fix plan: the owner required `Workspace checks`, `winstrata/merge-policy`, and an up-to-date branch, with GitHub Actions as the source and no bypass actors. Done before plan 004 merged.
- Retest result: plan 004 passed both required checks
- Current state: resolved

<a id="err-006"></a>

## ERR-006

- Error ID: ERR-006
- Discovery time: 2026-11-27, on plan 052 head `d180ae58afdfff1ce826875abb577792159e98a7`
- Related PR: GitHub PR #17, plan 052, before merge
- Environment: GitHub Actions merge-policy workflow evaluating that head against main `a2471d5fc13f0a307ee39d2629c454aea4537809`
- Reproduction method: the workflow check “Evaluate merge policy from main” posted the commit status `winstrata/merge-policy`
- Evidence: the published status failed with “PR title and branch must identify a plan ID in the roadmap”. `mergeable_state` was blocked. The script checked out main, whose roadmap had no 052, so `order.indexOf("052")` was negative. The branch and title were already `pr/052-process-exit-sample` and `PR 052: ...`. Linux job 140620679852 succeeded at 2026-11-27T16:21:28Z, Windows job 140620680173 succeeded at 2026-11-27T16:22:25Z, and Workspace job 140621425280 succeeded at 2026-11-27T16:22:30Z. [Workspace run](https://github.com/zemeng5208/winstrata/actions/runs/46032831553) · [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46032831547). The plan 008 pipe failure is [ERR-017](modules/services.md#err-017).
- Root cause: the policy script read the roadmap from main, which did not yet contain plan 052
- Impact: that head was not a review head. Linux, Windows, and Workspace checks had succeeded.
- Fix plan: when a pull request changes `docs/roadmap/PLAN.md`, read that file from the verified test merge and still reject a dropped or reordered existing ID. Implemented in `a6a22c200eca6d67f5cffff6f370d0537567850e` and merged as `004974215e239f96160b47d3eef40a84c316e802`.
- Retest result: the check “Evaluate merge policy from main” on that merge succeeded. [Policy run](https://github.com/zemeng5208/winstrata/actions/runs/46036724065/job/140633881742). The commit-status API for the merge SHA returned no contexts when this record was written.
- Current state: resolved

<a id="err-019"></a>

## ERR-019

- Error ID: ERR-019
- Discovery time: 2026-11-27T20:36:59Z
- Related PR: GitHub PR #29, plan 021, head `0b46a2edba97a587d774d1b721f714dde840f6a6`
- Environment: GitHub Actions `windows-2022`, Windows Server 2022
- Reproduction method: `cargo test --locked --workspace` reached `windows_trace_records_metadata_without_content`
- Evidence: the test created `observed.txt` and saw only `gap:SourceFailure`. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140726967687). Linux workspace checks on that head passed. `windows_file_watch_overflow_records_a_lost_gap` passed in the same Windows process. Workspace checks then failed because Windows failed. The published `winstrata/merge-policy` status failed with “Plan 020 must merge before plan 021”; that order result is expected and is not this defect.
- Root cause: `ReadDirectoryChangesW` was issued while `OVERLAPPED` still lived in a stack value. Pushing that value into the watch vector moved the structure. The kernel wrote the completion into the old address, and `GetOverlappedResult` read the empty copy.
- Impact: a real file create was reported as `source_failure`. The watch thread then stopped. Windows workspace checks failed.
- Fix plan: park the directory in the vector first, then issue the read in place. Keep the completion byte count in that same structure. The production buffer stays 16 KiB. Implemented in `dc9d9e378f9f585929f6acfc18944411f1bbcc75`.
- Retest result: the pass on `dc9d9e378f9f585929f6acfc18944411f1bbcc75` does not close this defect for the restack. On restacked head `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386`, Windows Server 2022 `cargo test --locked --workspace` passed. `windows_trace_records_metadata_without_content` passed with the other 7 trace tests. [Windows job](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732532200). `windows_file_watch_overflow_records_a_lost_gap` also passed in that job and does not reopen OI-018. This ERR-019 is the plan 021 `OVERLAPPED` defect in this file. Plan 022 records its separate Service Control Manager identity-denied defect as [ERR-020](modules/strata-services.md#err-020). This record does not replace that defect.
- Current state: resolved

<a id="err-037"></a>

## ERR-037

- Error ID: ERR-037
- Discovery time: 2026-12-11 at 15:07 +08:00 during PR #46 review. The same trigger failed on 057 on December 8.
- Related PR: Plan 002 merge policy, discovered in 057 and 058. The owner approved the trigger repair within 058 on December 11.
- Environment: GitHub Actions in this public repository, default event protection active.
- Reproduction method: open or update a PR targeting main. Inspect the merge-policy run and the commit status on the new head.
- Evidence: PR #46 runs 48731158931 and 48733590778 ended in startup_failure with zero jobs. The run annotation identifies the public-repository event policy. The head had no policy status until the main workflow was dispatched. [Failed run](https://github.com/zemeng5208/winstrata/actions/runs/48733590778).
- Root cause: the original automatic entry depended on pull_request_target, which GitHub now blocks by default in affected public repositories. [GitHub event policy](https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target#default-policy-for-pull_request_target).
- Impact: updating a PR could leave the required winstrata/merge-policy status missing. The Windows and Linux workspaces still ran.
- Fix plan: a PR metadata notification with empty permissions wakes the workflow on protected main. That workflow re-reads the actual PRs, commits, blockers and approvals through the API before publishing any status. The notification supplies no checkout, artifact or approval.
- Retest result: main workflow_dispatch evaluated real PR #46 and published the expected draft block. Nine local policy tests passed, including stale notifications, empty fork PR lists, wrong trigger, actual candidate parents and owner approval at the exact head. [Protected-main run](https://github.com/zemeng5208/winstrata/actions/runs/48733925612).
- Current state: Closed on merged main with PR #47. On protected main 7652bdf the automatic policy verified test merge 22b06887eefdaeebb7f109b380be790fd8146b5d and published failure / PR is in draft to b25031cd509e2975d257112dcadab9fc79d09fbb. [Notification](https://github.com/zemeng5208/winstrata/actions/runs/48737507154) · [Automatic policy](https://github.com/zemeng5208/winstrata/actions/runs/48737531052). [OI-064](OPEN_ITEMS.md#oi-064).

<a id="pr-047-policy-recheck"></a>

### Candidate verification after #49

On 2026-12-11 at 23:47 UTC [main policy run 48900621358](https://github.com/zemeng5208/winstrata/actions/runs/48900621358/job/150390413755) ran but failed to verify the #47 test merge. The PR API still returned `d6e3486` based on `c40e1bf` after main advanced to `552b3dc`. The exact cause of GitHub’s delay is unknown. No new policy status was issued by that run. The parent check correctly rejects stale candidates. The [033 synchronization](STATUS.md#pr-033-after-060) requests a fresh merge candidate with both current parents. Retest status and candidate identity are tracked on [#47](https://github.com/zemeng5208/winstrata/pull/47). The draft block must remain in force. See the prior [OI-064](OPEN_ITEMS.md#oi-064) occurrence.

<a id="err-101"></a>

## ERR-101

2026-12-13 19:54 UTC, Linux workspace, [plan 066](../roadmap/PLAN.md#pr-066). Running `node --test .github/scripts/merge-policy.test.mjs` after initially appending 066 passed 8/9. The roadmap had 67 entries while the test still expected 66 ending at 065. Only the uncommitted roadmap check was affected. Registered 066 and the follow-up documentation plan 067 in both roadmaps and the exact expected list, retaining all assertions and the production policy. Local retest passed 9/9 with 68 plans.

<a id="err-102"></a>

## ERR-102

2026-12-13 20:29 UTC, [068](STATUS.md#pr-068), Windows Server 2022, WebView2. The [first UI check](https://github.com/zemeng5208/winstrata/actions/runs/49159817381) assumed the desktop would be first in a ranked table. This produced a false failure after opening Settings → Self-monitoring. The isolated test branch now selects the host by name. The [retest](https://github.com/zemeng5208/winstrata/actions/runs/49159989730) found it in row 6 of 7 and passed including reopen. No product code or gate change.

<a id="err-167"></a>

## ERR-167

- 2026-12-23 06:47:51 UTC · [085](STATUS.md#pr-085) · [#94](https://github.com/zemeng5208/winstrata/pull/94) · GitHub Actions · [Policy log](https://github.com/zemeng5208/winstrata/actions/runs/51269326010/job/158370055696).
- Submitted a title starting with `PR 085` from `codex/085-process-modules`. Preflight checked plan order and title but missed the branch prefix required by `planId` on `b5f403ae`. The policy job ran successfully and set the PR status `winstrata/merge-policy` to failure, blocking the merge.
- Returned the PR to draft, preserving `15d74ebe` and its evidence. Created `pr/085-process-modules` from that commit for the same plan with only bilingual record updates. Match title, branch and roadmap ID before submission. Retain the original policy and protections. Verify the new candidate, policy and actual main.
- [#95](https://github.com/zemeng5208/winstrata/pull/95) passed the [existing policy](https://github.com/zemeng5208/winstrata/actions/runs/51273431601) on `b33437ab` and merged normally. Both checklists passed 54/54 and policy passed on main. Closed duplicate draft #94 after [verification](STATUS.md#post-085).

<a id="err-156"></a>

## ERR-156

- 2026-12-21 01:07:08 UTC · [081 / #89](STATUS.md#post-081) · GitHub Actions · [Main policy](https://github.com/zemeng5208/winstrata/actions/runs/50705229353/job/156463116889).
- After the merge, `main` advanced to `c5303f35` and the existing policy checked all open PRs targeting main. The log identified concurrent [#90](https://github.com/zemeng5208/winstrata/pull/90). API and Git refs still reported candidate `8934470d` with parents `9ecc0d8e` and `518aeb05`. Its first parent differed from main. No matching candidate appeared inside the existing retry window. GitHub refresh timing is unknown.
- The post-merge repository policy failed to establish a candidate for #90 on the new base. #89 had already [passed its own policy](https://github.com/zemeng5208/winstrata/actions/runs/50704971114) before merge. #90 closed and [#91](https://github.com/zemeng5208/winstrata/pull/91) superseded it. The [new main policy](https://github.com/zemeng5208/winstrata/actions/runs/50714650733) and the [original job rerun](https://github.com/zemeng5208/winstrata/actions/runs/50705229353/job/156578560644) passed after #91 merged. The rerun fetched protected main `f95ee21c` at that time. It did not reproduce the earlier timing of two concurrent heads. Retain the initial failure.

<a id="err-132"></a>

## ERR-132

2026-12-15 14:37:37 UTC · [078](STATUS.md#pr-078) · On Windows Server 2022 the [isolated diagnostic](https://github.com/zemeng5208/winstrata/actions/runs/49565157550) failed before compilation. Python 3.12 used cp1252 to read UTF-8 comments in `core/src/files.rs`. Decoding failed at byte offset 251, preventing both probes from running. Use `python -X utf8` on the diagnostic branch. [Both jobs passed](https://github.com/zemeng5208/winstrata/actions/runs/49565495916). Product and gate unchanged.
