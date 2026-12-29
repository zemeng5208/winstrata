# 全局错误登记

[English](../../records/ERRORS.md) · [未验收事项](OPEN_ITEMS.md) · [进度](STATUS.md) · [索引](../INDEX.md)

这是 [AG-25](../standards/DOCUMENTATION.md#ag-25) 和 [AG-63](../AGENTS.md#ag-63) 要求的全局错误登记。[STATUS.md](STATUS.md) 只链接到这里，不能代替本登记。模块拥有的错误以模块文件为准。下面的仓库和 CI 错误以本文件为准。已解决的错误永久留在历史中。未知字段写明未知。本计划不改产品代码。

ADR-001 仍然用 STATUS.md 记录进度和决策。该决定不代替本登记。

## 索引

| ID | 状态 | 权威位置 |
|---|---|---|
| ERR-000 | 已解决 | 本文件 |
| ERR-001 | 已解决 | 本文件 |
| ERR-002 | 已解决 | [工具链](modules/toolchain.md#err-002) |
| ERR-003 | 已解决 | [内核](modules/kernel.md#err-003) |
| ERR-004 | 已解决 | 本文件 |
| ERR-005 | 已解决 | [Core](modules/core.md#err-005) |
| ERR-006 | 已解决 | 本文件 |
| ERR-007 | 已解决 | [内核](modules/kernel.md#err-007) |
| ERR-008 | 已解决 | [内核](modules/kernel.md#err-008) |
| ERR-061 | 已修复并本地复测 | [内核](modules/kernel.md#err-061) |
| ERR-062 | 已修复并本地复测 | [内核](modules/kernel.md#err-062) |
| ERR-063 | 已修复并本地复测 | [内核](modules/kernel.md#err-063) |
| ERR-064 | 已修复并本地复测 | [内核](modules/kernel.md#err-064) |
| ERR-065 | 已修复并本地复测 | [内核](modules/kernel.md#err-065) |
| ERR-066 | 已修正并交叉检查，原生证据见 PR | [内核](modules/kernel.md#err-066) |
| ERR-067 | 已修正并交叉检查，原生证据见 PR | [内核](modules/kernel.md#err-067) |
| ERR-068 | 已修复并本地验证 | [services](modules/services.md#err-068) |
| ERR-069 | 已修复并本地验证 | [services](modules/services.md#err-069) |
| ERR-070 | 已修复，Windows 证据见 PR | [services](modules/services.md#err-070) |
| ERR-071 | 已修复并本地验证 | [desktop](modules/desktop.md#err-071) |
| ERR-072 | 已修复并本地验证 | [desktop](modules/desktop.md#err-072) |
| ERR-073 | 已修复并本地验证 | [strata-script](modules/strata-script.md#err-073) |
| ERR-074 | 已修复，原生复测结果见 PR | [core](modules/core.md#err-074) |
| ERR-075 | 已修复，原生复测结果见 PR | [desktop](modules/desktop.md#err-075) |
| ERR-076 | 已修复，原生复测结果见 PR | [strata-script](modules/strata-script.md#err-076) |
| ERR-077 | 已修复，原生复测结果见 PR | [strata-script](modules/strata-script.md#err-077) |
| ERR-078 | 重跑通过，原因待核查 | [desktop](modules/desktop.md#err-078) |
| ERR-079 | 已修复，原生复测结果见 PR | [desktop](modules/desktop.md#err-079) |
| ERR-085 | 已修复，原生复测结果见 PR | [desktop](modules/desktop.md#err-085) |
| ERR-086 | 已修复，原生复测结果见 PR | [desktop](modules/desktop.md#err-086) |
| ERR-091 | Windows 客户端已复测，待所有者确认关闭 | [desktop](modules/desktop.md#err-091)<a id="err-091"></a> |
| ERR-092 | 已复测两种主题，待所有者确认关闭 | [desktop](modules/desktop.md#err-092)<a id="err-092"></a> |
| ERR-093 | 快速设置及七项插件开关已复测，另见 ERR-098，待所有者确认关闭 | [desktop](modules/desktop.md#err-093)<a id="err-093"></a> |
| ERR-094 | Windows 图形程序启动已复测，待所有者确认关闭 | [desktop](modules/desktop.md#err-094)<a id="err-094"></a> |
| ERR-095 | 工作台和隔离宿主已复测，待所有者确认关闭 | [strata-script](modules/strata-script.md#err-095)<a id="err-095"></a> |
| ERR-096 | 2026-12-12 09:23:26 UTC 锁定后暂停返回 HTTP 400。Core 和[正式客户端](CLIENT_061.md)均已复测，锁定后暂停和停止均可在重启解锁后查到，待所有者确认关闭 | [core](modules/core.md#err-096)<a id="err-096"></a> |
| ERR-097 | 子进程和客户端已复测，待所有者确认关闭 | [desktop](modules/desktop.md#err-097)<a id="err-097"></a> |
| ERR-098 | 2026-12-12 UTC，Net 在 09:43:29、历史页面在 09:44:53 报 Windows 错误 32。四轮各 30 次 Net 启停及短时、持续占用测试通过，[正式客户端](CLIENT_061.md)实测进程 7 → 6 → 7，历史切换成功，待所有者确认关闭 | [core](modules/core.md#err-098)<a id="err-098"></a> |
| ERR-099 | 受控锁测试和两次客户端安全退出通过，待所有者确认关闭 | [desktop](modules/desktop.md#err-099)<a id="err-099"></a> |
| ERR-100 | 两种视口宽度已复测，待所有者确认关闭 | [desktop](modules/desktop.md#err-100)<a id="err-100"></a> |
| ERR-009 | 已解决 | [Core](modules/core.md#err-009) |
| ERR-010 | 已解决 | [Core](modules/core.md#err-010) |
| ERR-011 | 已解决 | [Core](modules/core.md#err-011) |
| ERR-012 | 已解决 | [Core](modules/core.md#err-012) |
| ERR-013 | 已解决 | [Core](modules/core.md#err-013)。与 ERR-005 是同一次缺陷。 |
| ERR-014 | 已解决 | [Core](modules/core.md#err-014) |
| ERR-015 | 已解决 | [协议](modules/protocols.md#err-015) |
| ERR-016 | 已解决 | [Core](modules/core.md#err-016) |
| ERR-017 | 已解决 | [服务](modules/services.md#err-017) |
| ERR-018 | 已解决 | [Core](modules/core.md#err-018) |
| ERR-019 | 已解决 | 本文件 |
| ERR-020 | 已解决 | [服务插件](modules/strata-services.md#err-020) |
| ERR-021 | 已解决 | [服务插件](modules/strata-services.md#err-021) |
| ERR-022 | 已解决 | [StrataScript](modules/strata-script.md#err-022) |
| ERR-023 | 已解决 | [Core](modules/core.md#err-023) |
| ERR-024 | 已解决 | [StrataScript](modules/strata-script.md#err-024) |
| ERR-025 | 已解决 | [StrataStorage](modules/strata-storage.md#err-025) |
| ERR-026 | 已解决 | [Core](modules/core.md#err-026) |
| ERR-027 | 已解决 | [Desktop](modules/desktop.md#err-027) |
| ERR-028 | 已在 Win11 和 Server 2022 合并候选验证修复 | [Core](modules/core.md#err-028) |
| ERR-029 | 已解决 | [Core](modules/core.md#err-029) |
| ERR-030 | 已解决 | [网络插件](modules/strata-net.md#err-030) |
| ERR-031 | 已解决 | [Core](modules/core.md#err-031) |
| ERR-032 | 已解决 | [Desktop](modules/desktop.md#err-032) |
| ERR-033 | 已解决 | [Desktop](modules/desktop.md#err-033) |
| ERR-034 | 已在 Win11 和 Server 2022 合并候选验证修复 | [Core](modules/core.md#err-034) |
| ERR-035 | 已在 Win11 和 Server 2022 合并候选验证修复 | [Core](modules/core.md#err-035) |
| ERR-036 | 已在 Win11 和 Server 2022 验证 | [Core](modules/core.md#err-036) |
| ERR-101 | 本地已修正并复测 | [本文件](#err-101) |
| ERR-102 | WebView2 测试定位已修正并复测 | [本文件](#err-102) |
| ERR-103 | 已修正空来源断言并复测 | [服务插件](modules/strata-services.md#err-103)<a id="err-103"></a> |
| ERR-104 | 已修正句柄生命周期并通过 Windows 复测 | [桌面](modules/desktop.md#err-104)<a id="err-104"></a> |
| ERR-105 | Linux 与 Windows Server 2022 已通过保险库回归测试 | [Core 与 Pulse](modules/core.md#err-105)<a id="err-105"></a> |
| ERR-106 | 暂停竞态已修正，主线复测通过 | [Pulse](modules/core.md#err-106)<a id="err-106"></a> |
| ERR-107 | 桌面停止流程已修正并复测 | [Desktop](modules/desktop.md#err-107)<a id="err-107"></a> |
| ERR-108 | 测试目录分配已修正，Linux 和 Windows 复测通过 | [Pulse](modules/core.md#err-108)<a id="err-108"></a> |
| ERR-109 | 同一提交复测通过，原因未明 | [网络插件](modules/strata-net.md#err-109)<a id="err-109"></a> |
| ERR-110 | 短批次断言已修正，另见 ERR-112 采样延迟 | [Pulse](modules/core.md#err-110)<a id="err-110"></a> |
| ERR-111 | 两次保护启动已按原期限并发复测 | [Pulse](modules/core.md#err-111)<a id="err-111"></a> |
| ERR-112 | Linux 传感器阻塞已修正，复测覆盖两次实测 | [Pulse](modules/core.md#err-112)<a id="err-112"></a> |
| ERR-113 | Linux 全新状态目录阻止首次配置，默认位置和自选位置已复测 | [桌面](modules/desktop.md#err-113)<a id="err-113"></a> |
| ERR-114 | 总览温度卡片裁切已修正，六种宽度复测通过 | [桌面](modules/desktop.md#err-114)<a id="err-114"></a> |
| ERR-115 | WebView2 用例已按实际内存路由复测 | [桌面](modules/desktop.md#err-115)<a id="err-115"></a> |
| ERR-116 | Windows 资源检查已用系统 tar 复测 | [桌面](modules/desktop.md#err-116)<a id="err-116"></a> |
| ERR-117 | Linux 全开探针误用 Windows 监视器，采样前停止 | [核心](modules/core.md#err-117)<a id="err-117"></a> |
| ERR-118 | 共享检索漏掉后续记录并可能包含已排除路径，原生检查通过 | [核心](modules/core.md#err-118)<a id="err-118"></a> |
| ERR-119 | 加密分页测试初始化已修正，两端复测通过 | [桌面](modules/desktop.md#err-119)<a id="err-119"></a> |
| ERR-120 | 两端各 14 种宽度下时间输入均完整可见 | [桌面](modules/desktop.md#err-120)<a id="err-120"></a> |
| ERR-121 | 窄窗口导航在两端复测通过 | [桌面](modules/desktop.md#err-121)<a id="err-121"></a> |
| ERR-122 | 原生和界面复测均已阻止跨类型和设备歧义关联 | [核心](modules/core.md#err-122)<a id="err-122"></a> |
| ERR-123 | 两端复测时间小数均完整显示 | [桌面](modules/desktop.md#err-123)<a id="err-123"></a> |
| ERR-124 | 两端实测曲线在待机和读取故障时清空，恢复后重绘 | [桌面](modules/desktop.md#err-124)<a id="err-124"></a> |
| ERR-125 | 两端验证了保存授权边界 | [核心](modules/core.md#err-125)<a id="err-125"></a> |
| ERR-126 | 两端验证有限重试、停写和手动恢复 | [核心](modules/core.md#err-126)<a id="err-126"></a> |
| ERR-127 | 两端复测变更授权前均已排空尾批 | [桌面](modules/desktop.md#err-127)<a id="err-127"></a> |
| ERR-128 | 原停机断言通过，两端各追加 12 次复测 | [核心](modules/core.md#err-128)<a id="err-128"></a> |
| ERR-129 | 大库轮流提交丢点修复，原脚本复测通过 | [核心](modules/core.md#err-129)<a id="err-129"></a> |
| ERR-130 | 跨会话测试改用独立启动目录，两端通过 | [核心](modules/core.md#err-130)<a id="err-130"></a> |
| ERR-131 | 078 候选和主线通过，另见 ERR-138 至 141 | [核心](modules/core.md#err-131)<a id="err-131"></a> |
| ERR-132 | 独立诊断脚本指定 UTF-8 后通过 | [本文件](#err-132) |
| ERR-133 | 市场测试改用真实勾选并通过两端验证 | [桌面](modules/desktop.md#err-133)<a id="err-133"></a> |
| ERR-134 | 两端市场标签换行复测通过 | [桌面](modules/desktop.md#err-134)<a id="err-134"></a> |
| ERR-135 | 按实际组件标记定位，六组占用检查通过 | [桌面](modules/desktop.md#err-135)<a id="err-135"></a> |
| ERR-136 | 恢复提示逐行检查和截图复验通过 | [桌面](modules/desktop.md#err-136)<a id="err-136"></a> |
| ERR-137 | 锁定用例独立确定读取起点，两端回归通过 | [核心](modules/core.md#err-137)<a id="err-137"></a> |
| ERR-138 | Process 暂停时检查点晚到，候选和合并后双端复验通过 | [核心](modules/core.md#err-138)<a id="err-138"></a> |
| ERR-139 | Services 暂停时计数滞后，候选和合并后双端复验通过 | [服务](modules/strata-services.md#err-139)<a id="err-139"></a> |
| ERR-140 | Startup 暂停时计数滞后，候选和合并后双端复验通过 | [启动项](modules/strata-startup.md#err-140)<a id="err-140"></a> |
| ERR-141 | 宿主将拒绝应答误作确认，候选和合并后双端复验通过 | [核心](modules/core.md#err-141)<a id="err-141"></a> |
| ERR-142 | 恢复 Alert 的图标列，两端验证标题未遮挡 | [桌面](modules/desktop.md#err-142)<a id="err-142"></a> |
| ERR-143 | 24 个市场方块复用矢量图标，两端通过 | [桌面](modules/desktop.md#err-143)<a id="err-143"></a> |
| ERR-144 | 宿主关闭时跳过采样检查点，候选和合并后双端复验通过 | [核心](modules/core.md#err-144)<a id="err-144"></a> |
| ERR-145 | 首轮退出修复未编译，双端编译和宿主重开复测通过 | [核心](modules/core.md#err-145)<a id="err-145"></a> |
| ERR-146 | 并发采集器测试的临时目录重名，双端各四轮通过 | [核心](modules/core.md#err-146)<a id="err-146"></a> |
| ERR-147 | 088、090、091 冷启动超时复测通过，095 首次挂接超时，客户端仍待验 | [桌面](modules/desktop.md#err-147)<a id="err-147"></a> |
| ERR-148 | Windows 已挂载后未在 10 秒内读取首个官方状态，候选和主线复验通过，客户端冷启动待验 | [桌面](modules/desktop.md#err-148)<a id="err-148"></a> |
| ERR-149 | Windows Budget 并发测试目录冲突，Budget 与 Script 已修复复测 | [核心](modules/core.md#err-149)<a id="err-149"></a> |
| ERR-150 | Windows 在宿主退出测试期限内未见 Startup 达到三次采样，候选和合并后双端复验通过 | [启动项](modules/strata-startup.md#err-150)<a id="err-150"></a> |
| ERR-151 | Linux 原生子进程漏掉主目录内的授权程序，已修复复测 | [软件](modules/strata-apps.md#err-151)<a id="err-151"></a> |
| ERR-152 | 共享视图在提供方退出后仍显示旧结果，双端修复复测通过 | [软件](modules/strata-apps.md#err-152)<a id="err-152"></a> |
| ERR-153 | 共享视图误将回退长度显示为分配空间，已改为句柄实测或未知 | [软件](modules/strata-apps.md#err-153)<a id="err-153"></a> |
| ERR-154 | 共享视图英文单数使用复数文案，已修复，双端实际复测通过 | [桌面](modules/desktop.md#err-154)<a id="err-154"></a> |
| ERR-155 | 083 新实时接口在暂停时仍确认成功，已修复，双端原断言通过 | [Core](modules/core.md#err-155)<a id="err-155"></a> |
| ERR-156 | 081 合并后的独立策略运行无法核对并行 PR #90 的候选，并行 PR 结束后原任务复验通过 | [本文件](#err-156) |
| ERR-157 | 独立验证脚本丢失数字转义，改为显式范围后两端均识别采样序号 | [桌面](modules/desktop.md#err-157)<a id="err-157"></a> |
| ERR-158 | 遥测表和按钮越过窄窗口边界，复用原布局换行后双端复验通过 | [桌面](modules/desktop.md#err-158)<a id="err-158"></a> |
| ERR-159 | 界面单独复跑漏带测试脚本，补齐后双端通过 | [桌面](modules/desktop.md#err-159)<a id="err-159"></a> |
| ERR-160 | 084 已修复恢复后漏读首帧，候选及主线均通过 | [桌面](modules/desktop.md#err-160)<a id="err-160"></a> |
| ERR-161 | 084 调试页未发现现象未再出现，保留启动跟踪 | [桌面](modules/desktop.md#err-161)<a id="err-161"></a> |
| ERR-162 | 085 选择器路径往返，候选与主线复验通过 | [桌面](modules/desktop.md#err-162)<a id="err-162"></a> |
| ERR-163 | 085 采样等待与服务配置读取，候选与主线复验通过 | [Core](modules/core.md#err-163)<a id="err-163"></a> |
| ERR-164 | 085 延迟页误清新图，候选与主线复验通过 | [StrataDependency](modules/strata-dependency.md#err-164)<a id="err-164"></a> |
| ERR-165 | 085 范围收窄时的拒绝访问，候选与主线复验通过 | [StrataDependency](modules/strata-dependency.md#err-165)<a id="err-165"></a> |
| ERR-166 | 085 Windows 短名优先级，候选与主线复验通过 | [StrataDependency](modules/strata-dependency.md#err-166)<a id="err-166"></a> |
| ERR-167 | 085 分支前缀错误，#95 依原策略提交，候选与主线复验通过 | [本文件](#err-167) |
| ERR-168 | 086 同一实例登记被拒时返回 400，已恢复 403，双端通过，候选与主线各 55/55 通过 | [桌面](modules/desktop.md#err-168)<a id="err-168"></a> |
| ERR-169 | 依赖插件重选后旧图可读，085 主线双端复现，086 双端复测通过，候选与主线各 55/55 通过 | [Core](modules/core.md#err-169)<a id="err-169"></a> |
| ERR-170 | 086 一人请求无效偏移使另一读者失去当前图，双端已复测，候选与主线各 55/55 通过 | [Core](modules/core.md#err-170)<a id="err-170"></a> |
| ERR-171 | 087 安全设置读取失败时避免误报，候选与主线对应检查通过 | [StrataSecurity](modules/strata-security.md#err-171)<a id="err-171"></a> |
| ERR-172 | 087 独立安全检查不再被 Process 变更取消，候选与主线对应检查通过 | [Core](modules/core.md#err-172)<a id="err-172"></a> |
| ERR-173 | 087 Windows 并发验证在首次操作完成前查找下一按钮，已按原期限核实按钮就绪并双端通过 | [桌面](modules/desktop.md#err-173)<a id="err-173"></a> |
| ERR-174 | 087 主线退出后 WebView2 目录残留，088 定向复测通过，修订候选与主线均通过 | [桌面](modules/desktop.md#err-174)<a id="err-174"></a> |
| ERR-175 | 087 主线 Ubuntu 字体下载耗尽作业期限，原提交原期限复跑通过 | [桌面](modules/desktop.md#err-175)<a id="err-175"></a> |
| ERR-176 | 088 原图请求失败未复现，修订候选和主线复测通过，保留原因未知和客户端复验 | [Core](modules/core.md#err-176)<a id="err-176"></a> |
| ERR-177 | 088 Ubuntu 测试程序写占用，双端定向复测通过，修订候选与主线均通过 | [软件](modules/strata-apps.md#err-177)<a id="err-177"></a> |
| ERR-178 | 088 追加诊断按钮名已修正，四台 28 组通过 | [桌面](modules/desktop.md#err-178)<a id="err-178"></a> |
| ERR-179 | 088 服务枚举改为严格增长，真实小缓冲清单通过，修订候选与主线均通过 | [StrataServices](modules/strata-services.md#err-179)<a id="err-179"></a> |
| ERR-180 | 088 核实前次单人请求完成，四人冷启动及重查通过，修订候选与主线均通过 | [桌面](modules/desktop.md#err-180)<a id="err-180"></a> |
| ERR-181 | 090 联合预览测试遗漏桌面启用，修正后双端复测通过 | [桌面](modules/desktop.md#err-181)<a id="err-181"></a> |
| ERR-182 | 090 并发预览测试在写入基线后启用加密，调整顺序后双端复测通过 | [桌面](modules/desktop.md#err-182)<a id="err-182"></a> |
| ERR-183 | 091 Core 磁盘模块命名冲突已修复，候选与主线复验通过 | [Core](modules/core.md#err-183)<a id="err-183"></a> |
| ERR-184 | 091 磁盘与存储页溢出、图表告警和离页重挂载已修复，候选与主线复验通过 | [桌面](modules/desktop.md#err-184)<a id="err-184"></a> |
| ERR-185 | 共享帧所有权及导入修正后双端工作区均通过，见 [092 复核](STATUS.md#post-092) | [Core](modules/core.md#err-185)<a id="err-185"></a> |
| ERR-186 | 首次实测超时。唤醒与检查点修复后通过，保留原失败机文件耗时未知，见 [092 复核](STATUS.md#post-092) | [StrataApps](modules/strata-apps.md#err-186)<a id="err-186"></a> |
| ERR-187 | 092 内存路由改验目标页标题，双端界面与隐私复测 10/10 通过 | [桌面](modules/desktop.md#err-187)<a id="err-187"></a> |
| ERR-188 | Windows 高分辨率计时复测九段完整通过 | [Core](modules/core.md#err-188)<a id="err-188"></a> |
| ERR-189 | Windows 冷启动配对读取超时已修复，保留原期限，见 [092 复核](STATUS.md#post-092) | [Core](modules/core.md#err-189)<a id="err-189"></a> |
| ERR-190 | Windows 安全页首次读取失败，两个阶段复测均通过，原单次根因未知，见 [092 复核](STATUS.md#post-092) | [桌面](modules/desktop.md#err-190)<a id="err-190"></a> |
| ERR-191 | 依赖图已恢复原行容量，双端满页复测通过 | [StrataDependency](modules/strata-dependency.md#err-191)<a id="err-191"></a> |
| ERR-192 | 跨组旧帧投递已修复，双端两种次序复测通过 | [Core](modules/core.md#err-192)<a id="err-192"></a> |
| ERR-193 | 首次分页失败后分块、响应和宿主游标清理回归通过，见 [092 复核](STATUS.md#post-092) | [Core](modules/core.md#err-193)<a id="err-193"></a> |
| ERR-194 | Linux 进程树已计入内存缺失，三项回归通过 | [Core](modules/core.md#err-194)<a id="err-194"></a> |
| ERR-195 | 手动刷新下网络页未识别暂停，复用只读状态检查与实例重置后双端 2/2 通过（`51916446640`），见 [092 复核](STATUS.md#post-092) | [桌面](modules/desktop.md#err-195)<a id="err-195"></a> |
| ERR-196 | WebView2 C 盘 HTTP 与 GPU 磁盘缓存风暴（`156.27 s` 逻辑写 `650.449 MB` / 同期 C 盘系统写 `481.22 MB`） · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-196)<a id="err-196"></a> |
| ERR-197 | `strata.pulse` 冗余明文 `history.jsonl`（+`2.49 MB`，约 `1.46 GB/day`）与 `latest.json` D 盘写入 · [093 候选与主线](STATUS.md#post-093)均通过 | [核心](modules/core.md#err-197)<a id="err-197"></a> |
| ERR-198 | `Core::markers()` 每次 2 s `/state` 轮询重放 `journal.wsj`（读 `258.713 MB` / CPU `14.578 s`） · [093 候选与主线](STATUS.md#post-093)均通过 | [核心](modules/core.md#err-198)<a id="err-198"></a> |
| ERR-199 | GUI 仅接入 13/25 官方插件（屏蔽 11 个非救援插件）且缺少热重载动作 · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-199)<a id="err-199"></a> |
| ERR-200 | 仅无头基准盲区（`all_live.rs` 无 WebView2）与 `official_gui.rs` 缺少断言（另开 AG-60 PR 修订 `TESTING.md`） · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-200)<a id="err-200"></a> |
| ERR-201 | 标记缓存用例重复提交同一段 · [093 候选与主线](STATUS.md#post-093)均通过 | [Core](modules/core.md#err-201)<a id="err-201"></a> |
| ERR-202 | Pulse 暂停测试仍读取旧文件 · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-202)<a id="err-202"></a> |
| ERR-203 | WebView2 环境选项无效 · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-203)<a id="err-203"></a> |
| ERR-204 | 窗口测试可能读到上次附加状态 · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-204)<a id="err-204"></a> |
| ERR-205 | 市场测试定位了错误的救援控件 · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-205)<a id="err-205"></a> |
| ERR-206 | Linux 实时查询断言误拒缓存温度 · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-206)<a id="err-206"></a> |
| ERR-207 | 插件页未明确标注进程监视入口 · [093 候选与主线](STATUS.md#post-093)均通过 | [桌面](modules/desktop.md#err-207)<a id="err-207"></a> |
| ERR-208 | 核心错误登记重复了 ERR-201 锚点 | [核心](modules/core.md#err-208)<a id="err-208"></a> |
| ERR-209 | 文件计量误计了被拒绝的快速 I/O 尝试 | [桌面](modules/desktop.md#err-209)<a id="err-209"></a> |
| ERR-210 | Windows 工具链步骤插入后计量工作流无效 | [桌面](modules/desktop.md#err-210)<a id="err-210"></a> |
| ERR-211 | Windows 两路文件事件会话重复报告相同写入 · 单会话复验通过 | [桌面](modules/desktop.md#err-211)<a id="err-211"></a> |
| ERR-212 | 094 的 Windows 验证中依赖活动返回 unavailable · 原样复测通过，根因未知 | [桌面](modules/desktop.md#err-212)<a id="err-212"></a> |
| ERR-213 | GitHub 托管机检出前域名解析失败 · 原样复测通过 | [桌面](modules/desktop.md#err-213)<a id="err-213"></a> |
| ERR-214 | 总览存储条和中文丢包文案显示未经测量的值 · 095 已修正 | [桌面](modules/desktop.md#err-214)<a id="err-214"></a> |
| ERR-215 | 附加双语核对错误要求两种语言使用相同缩写 · 已修正复测 | [桌面](modules/desktop.md#err-215)<a id="err-215"></a> |
| ERR-216 | 独立托盘试验快速重开遗留旧 WebView2 目录 · U07-A 跟踪 | [桌面](modules/desktop.md#err-216)<a id="err-216"></a> |
| ERR-217 | 总览导航探针误用地址栏核对内存路由 · 已复测 | [桌面](modules/desktop.md#err-217)<a id="err-217"></a> |
| ERR-218 | 一小时运行中主进程 15 秒逻辑读取超过 5 MiB · 候选与主线复验通过 | [桌面](modules/desktop.md#err-218)<a id="err-218"></a> |
| ERR-219 | 网络统计读取失败时可能被默认值覆盖 · 开放 | [StrataNet](modules/strata-net.md#err-219)<a id="err-219"></a> |
| ERR-220 | 首次拓扑请求可将未验证字段写入统计配置 · 开放 | [StrataNet](modules/strata-net.md#err-220)<a id="err-220"></a> |
| ERR-221 | Windows 安全页隐私流程未取得配对结果 · 开放 | [桌面](modules/desktop.md#err-221)<a id="err-221"></a> |
| ERR-222 | 磁盘诊断混计分页写，按打开实例无法关联磁盘事件 | [桌面](modules/desktop.md#err-222)<a id="err-222"></a> |
| ERR-223 | 网络请求可覆盖选定网卡，改动范围后可能复用旧快照 | [strata-net](modules/strata-net.md#err-223)<a id="err-223"></a> |
| ERR-224 | 网络攒批试验在正常退出时可能丢失末批累计值 | [strata-net](modules/strata-net.md#err-224)<a id="err-224"></a> |
| ERR-225 | 可选的目录变化诊断有一次文件观测未完成 | [桌面](modules/desktop.md#err-225)<a id="err-225"></a> |
| ERR-226 | 网卡操作栏在 834 像素窗口超出内容区 | [桌面](modules/desktop.md#err-226)<a id="err-226"></a> |
| ERR-227 | 窄屏下网络响应详情宽于容器 | [桌面](modules/desktop.md#err-227)<a id="err-227"></a> |
| ERR-228 | 关窗诊断在会话终止后才读取网络计数 | [桌面](modules/desktop.md#err-228)<a id="err-228"></a> |
| ERR-229 | Pulse 新增批量回读用例误判同刻顺序 | [core](modules/core.md#err-229)<a id="err-229"></a> |
| ERR-230 | 冷扫描分段计时误用了文件名作为模块名 | [strata-startup](modules/strata-startup.md#err-230)<a id="err-230"></a> |
| ERR-231 | 两个网络进程可能争写同一累计文件 | [strata-net](modules/strata-net.md#err-231)<a id="err-231"></a> |
| ERR-232 | 顺序清单已加入 096，固定总数仍只覆盖 000～095 | [桌面](modules/desktop.md#err-232)<a id="err-232"></a> |
| ERR-233 | Windows 文件计量有两次写请求缺少完成事件 | [桌面](modules/desktop.md#err-233)<a id="err-233"></a> |
| ERR-234 | Windows 跨消费者首次读取服务及启动项失败 | [桌面](modules/desktop.md#err-234)<a id="err-234"></a> |
| ERR-235 | 切换页面可能重复挂载，导致网络采样发出两次 | [桌面](modules/desktop.md#err-235)<a id="err-235"></a> |
| ERR-236 | WebView2 超过原有十秒上限才附加 | [桌面](modules/desktop.md#err-236)<a id="err-236"></a> |
| ERR-237 | WebView2 进程在原清理期限内未退出 | [桌面](modules/desktop.md#err-237)<a id="err-237"></a> |
| ERR-238 | Pulse 仅测试使用的 ErrorKind 导入阻塞严格构建 | [core](modules/core.md#err-238)<a id="err-238"></a> |
| ERR-239 | Ubuntu 市场检查未找到浏览器页面 | [桌面](modules/desktop.md#err-239)<a id="err-239"></a> |
| ERR-240 | 更改网卡范围导致 Pulse 被重启 | [桌面](modules/desktop.md#err-240)<a id="err-240"></a> |
| ERR-241 | 一小时测量中未能找到全部监视进程 | [桌面](modules/desktop.md#err-241)<a id="err-241"></a> |
| ERR-242 | 重试时比较两个滚动页漏查首条测量 | [桌面](modules/desktop.md#err-242)<a id="err-242"></a> |
| ERR-243 | 新窗口沿用了上一个窗口的挂载标记 | [桌面](modules/desktop.md#err-243)<a id="err-243"></a> |
| ERR-244 | Ubuntu 服务隐私验证在安装字体时中断 | [桌面](modules/desktop.md#err-244)<a id="err-244"></a> |
| ERR-245 | 兼容文件更新失败后性能页可能显示上一批的提交号 | [core](modules/core.md#err-245)<a id="err-245"></a> |
| ERR-246 | WebView2 创建途中退出时临时目录仍被占用 | [桌面](modules/desktop.md#err-246)<a id="err-246"></a> |
| ERR-247 | Apps 隔离检查在超过 8 秒空闲自动锁定后未读到存活 PID | [StrataApps](modules/strata-apps.md#err-247)<a id="err-247"></a> |
| ERR-248 | 刷新保存状态会清空尚未应用的周期选择 | [桌面](modules/desktop.md#err-248)<a id="err-248"></a> |
| ERR-249 | 首次挂载中从托盘恢复可能接回旧控制器 | [桌面](modules/desktop.md#err-249)<a id="err-249"></a> |
| ERR-250 | 不支持托盘释放的平台仍能写入释放设置 | [桌面](modules/desktop.md#err-250)<a id="err-250"></a> |
| ERR-251 | 策略预览阻塞编译且未完整比较同编号事件 | [core](modules/core.md#err-251)<a id="err-251"></a> |
| ERR-252 | Windows 拒绝刚刚记录的授权范围内档案 | [core](modules/core.md#err-252)<a id="err-252"></a> |
| ERR-253 | Linux 归档拒绝请求时连接被重置 | [桌面](modules/desktop.md#err-253)<a id="err-253"></a> |
| ERR-254 | 设置页工作区路径无法完整显示 | [桌面](modules/desktop.md#err-254)<a id="err-254"></a> |
| ERR-255 | Windows 上 25 条预览事件超过字节上限 | [core](modules/core.md#err-255)<a id="err-255"></a> |
| ERR-256 | Windows 旧检索入口漏掉已授权应用档案 | [core](modules/core.md#err-256)<a id="err-256"></a> |
| ERR-257 | 策略设置窄窗口操作越界 | [桌面](modules/desktop.md#err-257)<a id="err-257"></a> |
| ERR-258 | 应用档案的起止日期被裁切 | [桌面](modules/desktop.md#err-258)<a id="err-258"></a> |
| ERR-259 | 托管标签页验证停在首屏 | [桌面](modules/desktop.md#err-259)<a id="err-259"></a> |
| ERR-260 | 隐藏策略页会清除尚未保存的修改 | [桌面](modules/desktop.md#err-260)<a id="err-260"></a> |
| ERR-037 | 已在合并后的 main 验证并解决 | [本文件](#err-037) |
| ERR-038 | 033 宿主验收断言已修复 | [StrataTrust](modules/strata-trust.md#err-038) |
| ERR-039 | 已修复，Windows 11 复测通过 | [共享存储](modules/core.md#err-039) |
| ERR-040 | 已修复，Windows 11 复测通过 | [StrataTrust](modules/strata-trust.md#err-040) |
| ERR-041 | 已修正测试环境并复测 | [Core](modules/core.md#err-041) |
| ERR-042 | 已通过 Windows 和 Linux 复测 | [Core](modules/core.md#err-042) |
| ERR-043 | 已修复并通过真实宿主复测 | [StrataTrust](modules/strata-trust.md#err-043) |
| ERR-044 | 已修复取消竞态，Windows 11 宿主连续八轮通过 | [StrataTrust](modules/strata-trust.md#err-044) |
| ERR-045 | 已修复确认清理分段后的换钥问题并复测 | [Core](modules/core.md#err-045) |
| ERR-046 | 已修复并行测试目录重名并复测 | [StrataTrust](modules/strata-trust.md#err-046) |
| ERR-047 | 059 已修复并在 Linux 宿主复测 | [desktop](modules/desktop.md#err-047) |
| ERR-048 | 059 已修复并在 Linux 宿主复测 | [core](modules/core.md#err-048) |
| ERR-049 | 059 已修复并在 Linux 宿主复测 | [core](modules/core.md#err-049) |
| ERR-050 | 059 已修复并在 Linux 宿主复测 | [core](modules/core.md#err-050) |
| ERR-051 | 059 已修复并在 Linux 宿主复测 | [core](modules/core.md#err-051) |
| ERR-052 | 059 已修复并在 Linux 宿主复测 | [desktop](modules/desktop.md#err-052) |
| ERR-053 | 059 已修复并在 Linux 宿主复测 | [desktop](modules/desktop.md#err-053) |
| ERR-054 | 059 已修复并在 Linux 宿主复测 | [desktop](modules/desktop.md#err-054) |
| ERR-055 | 059 已修复并在 Linux 宿主复测 | [core](modules/core.md#err-055) |
| ERR-056 | 059 已修复并在 Linux 宿主复测 | [core](modules/core.md#err-056) |
| ERR-057 | 059 已修复并在 Linux 宿主复测 | [desktop](modules/desktop.md#err-057) |
| ERR-058 | 已在 Linux 修复并复测 | [Core](modules/core.md#err-058) |
| ERR-059 | 已修正测试准备流程并在 Linux 复测 | [StrataTrust](modules/strata-trust.md#err-059) |
| ERR-060 | 已修复并在本地复测 | [Core](modules/core.md#err-060) |
| ERR-080 | 已在 Linux 和 Windows Server 2022 复测 | [StrataDependency](modules/strata-dependency.md#err-080) |
| ERR-081 | 已在 Linux 和 Windows Server 2022 复测 | [StrataDependency](modules/strata-dependency.md#err-081) |
| ERR-082 | 已在 Linux 和 Windows Server 2022 复测 | [StrataDependency](modules/strata-dependency.md#err-082) |
| ERR-083 | 已在 Linux 和 Windows Server 2022 复测 | [StrataDependency](modules/strata-dependency.md#err-083) |
| ERR-084 | 已在 Linux 和 Windows Server 2022 复测 | [StrataDependency](modules/strata-dependency.md#err-084) |
| ERR-087 | 已在 Linux 和 Windows Server 2022 复测 | [StrataDependency](modules/strata-dependency.md#err-087) |
| ERR-088 | 已修复并在本机复测 | [StrataDependency](modules/strata-dependency.md#err-088) |
| ERR-089 | 已修复并在本机复测 | [StrataDependency](modules/strata-dependency.md#err-089) |
| ERR-090 | 已修复并在本机复测 | [StrataHealth](modules/strata-health.md#err-090) |

[`plugins/strata-storage`](modules/strata-storage.md) 记录了 [ERR-025](modules/strata-storage.md#err-025)，只对头 `2b4a20271a626607cdff60f1b97db62de930cda7` 和 Windows 作业 140822369803 解决。[OI-058](OPEN_ITEMS.md#oi-058) 只对同一个头和同一个作业关闭。作业 140803723177 不关闭它。更后的头不沿用这两次关闭。`plugins/strata-script` 的 [ERR-024](modules/strata-script.md#err-024) 已对头 `a4f2edd6efd32a504723664f037677f294279592` 的 Windows 复测解决，作业 140790098053。[ERR-022](modules/strata-script.md#err-022) 保持已解决。Windows AppContainer 缺口是 [OI-045](OPEN_ITEMS.md#oi-045)，不是错误。[ERR-020](modules/strata-services.md#err-020) 和 [ERR-021](modules/strata-services.md#err-021) 属于 `strata.services`。

`plugins/strata-tag` 没有未解决错误。[OI-055](OPEN_ITEMS.md#oi-055) 只对头 `a4f2edd6efd32a504723664f037677f294279592` 和 Windows 作业 140790098053 关闭。这次关闭不是超出该作业的编写主机通过，也不是豁免。[OI-054](OPEN_ITEMS.md#oi-054) 和 [OI-056](OPEN_ITEMS.md#oi-056) 保持开放。计划 028 保留 OI-052 和 OI-053。本文件不改写它们。[ERR-021](modules/strata-services.md#err-021) 仍属于服务。

计划 028 的模块登记在[过滤插件](modules/strata-filter.md)。该文件尚未记录错误。[OI-052](OPEN_ITEMS.md#oi-052) 对头 `bc009ea2ee3481ae8a9fea295c246380249cd32a` 上的 Windows Server 2022 作业已经关闭。[OI-053](OPEN_ITEMS.md#oi-053) 仍是 Windows 页面缺口。这两项都不是错误编号。

计划 023 的模块登记在[启动插件](modules/strata-startup.md)。079 追加 [ERR-140](modules/strata-startup.md#err-140)。[OI-049](OPEN_ITEMS.md#oi-049) 是 Windows 启动项缺口，不是错误编号。

计划 031 的模块登记在[网络插件](modules/strata-net.md)，其中记录的 [ERR-030](modules/strata-net.md#err-030) 已在头 `fc75e7e80abd5602e222fc4a7738536ccd759b3b` 的 Linux 作业 `141355286531` 与 Windows 作业 `141355286845` 解决。[OI-017](OPEN_ITEMS.md#oi-017)、[OI-025](OPEN_ITEMS.md#oi-025)、[OI-034](OPEN_ITEMS.md#oi-034) 与 [E2E-04](OPEN_ITEMS.md#e2e-04) 记录未完成验证与设计待决事项，不是错误编号。

计划 032 的模块登记在[磁盘插件](modules/strata-disk.md)。截至提交，本模块自身无未解决缺陷；在 PR 032 Windows 集成测试期间发现的 Windows `Anchor::open_child` `PrivateAccess` 悬垂指针问题已作为 [ERR-031](modules/core.md#err-031) 在 Core 修复并闭环。计划 058 后续的 Windows 复验见 [Core 登记](modules/core.md#err-028)。

ERR-005 是 main `a2471d5fc13f0a307ee39d2629c454aea4537809` 上的 Windows 进程退出失败。ERR-013 是同一次缺陷。计划 052 是指定的修复，已合并为 `004974215e239f96160b47d3eef40a84c316e802`。该提交的 Windows 工作区检查通过。计划 051 不实现这项修复。

<a id="err-000"></a>

## ERR-000

- Error ID: ERR-000
- 发现时间: 2026-11-27。没有记录时钟时间。
- 关联 PR: 仓库初始化，计划 000 合并之前
- 环境: 通过 GitHub HTTPS 推送开发分支
- 复现方法: 通过 HTTPS 推送开发分支
- 证据: GitHub 返回 HTTP 403。个人账号下没有覆盖该仓库的安装。所有者配置后，一次开发分支试推送成功。
- 根因: 集成没有覆盖该仓库的安装
- 影响: 开发分支推送被拒绝
- 修复计划: 所有者配置。已完成。
- 重测结果: 试推送成功
- 当前状态: 已解决

<a id="err-001"></a>

## ERR-001

- Error ID: ERR-001
- 发现时间: 2026-11-27。没有记录时钟时间。
- 关联 PR: 仓库保护，规则集生效之前
- 环境: GitHub 规则集 API
- 复现方法: 通过集成创建保护规则集
- 证据: GitHub 返回 HTTP 403。所有者保存了 [Protect main](https://github.com/zemeng5208/winstrata/rules/28217627)。查询分支、规则集和生效规则确认已启用。集成仍然缺少设置权限。
- 根因: 集成无权创建规则集
- 影响: 自动创建规则集失败。保护随后由所有者保存。
- 修复计划: 所有者已保存规则集。集成缺少设置权限仍是集成能力的记录限制，不是未解决的产品缺陷。
- 重测结果: 生效规则显示规则集已启用
- 当前状态: 已解决

<a id="err-004"></a>

## ERR-004

- Error ID: ERR-004
- 发现时间: 2026-11-27，计划 003 合并期间
- 关联 PR: GitHub PR #4，计划 003
- 环境: GitHub Actions 合并策略和 main 分支保护
- 复现方法: 在只强制 Workspace checks、且未开启严格最新基线时合并计划 003
- 证据: [PR 003 策略失败](https://github.com/zemeng5208/winstrata/actions/runs/45964752411)。[PR 003 主分支 CI](https://github.com/zemeng5208/winstrata/actions/runs/45965182726)。计划 004 头 `1788410` 通过两项检查。[PR 004 策略通过](https://github.com/zemeng5208/winstrata/actions/runs/45968732577)。[生效规则](https://api.github.com/repos/zemeng5208/winstrata/rules/branches/main)。
- 根因: 当时尚未采用后来会阻断失败策略状态的必需检查和最新基线规则
- 影响: 计划 003 在策略检查失败时被合并
- 修复计划: 所有者要求 `Workspace checks`、`winstrata/merge-policy` 和分支保持最新，来源为 GitHub Actions，绕过名单为空。计划 004 合并前已完成。
- 重测结果: 计划 004 通过两项必需检查
- 当前状态: 已解决

<a id="err-006"></a>

## ERR-006

- Error ID: ERR-006
- 发现时间: 2026-11-27，计划 052 的头 `d180ae58afdfff1ce826875abb577792159e98a7`
- 关联 PR: GitHub PR #17，计划 052，合并前
- 环境: GitHub Actions 合并策略工作流，对照 main `a2471d5fc13f0a307ee39d2629c454aea4537809` 评估该头
- 复现方法: 工作流检查 “Evaluate merge policy from main” 发布提交状态 `winstrata/merge-policy`
- 证据: 已发布状态失败，说明是 “PR title and branch must identify a plan ID in the roadmap”。`mergeable_state` 是 blocked。脚本检出的 main 路线图没有 052，因此 `order.indexOf("052")` 为负。分支和标题已经是 `pr/052-process-exit-sample` 和 `PR 052: ...`。Linux 作业 140620679852 于 2026-11-27T16:21:28Z 成功，Windows 作业 140620680173 于 2026-11-27T16:22:25Z 成功，Workspace 作业 140621425280 于 2026-11-27T16:22:30Z 成功。[工作区运行](https://github.com/zemeng5208/winstrata/actions/runs/46032831553) · [策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46032831547)。计划 008 的管道失败是 [ERR-017](modules/services.md#err-017)。
- 根因: 策略脚本读取的是当时还不包含计划 052 的 main 路线图
- 影响: 那个头不是审查头。Linux、Windows 和 Workspace 检查已经成功。
- 修复计划: 当拉取请求修改 `docs/roadmap/PLAN.md` 时，从已验证的测试合并提交读取该文件，并且仍然拒绝删除或重排已有编号。实现于 `a6a22c200eca6d67f5cffff6f370d0537567850e`，并合并为 `004974215e239f96160b47d3eef40a84c316e802`。
- 重测结果: 该合并上的 “Evaluate merge policy from main” 检查成功。[策略运行](https://github.com/zemeng5208/winstrata/actions/runs/46036724065/job/140633881742)。写这份记录时，该合并提交的提交状态 API 没有返回状态上下文。
- 当前状态: 已解决

<a id="err-019"></a>

## ERR-019

- Error ID: ERR-019
- 发现时间: 2026-11-27T20:36:59Z
- 关联 PR: GitHub PR #29，计划 021，头 `0b46a2edba97a587d774d1b721f714dde840f6a6`
- 环境: GitHub Actions `windows-2022`，Windows Server 2022
- 复现方法: `cargo test --locked --workspace` 进入 `windows_trace_records_metadata_without_content`
- 证据: 测试创建了 `observed.txt`，只看到 `gap:SourceFailure`。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46064663019/job/140726967687)。该头的 Linux 工作区检查通过。同一个 Windows 进程里 `windows_file_watch_overflow_records_a_lost_gap` 通过。随后 Workspace 检查失败，因为 Windows 失败。已发布的 `winstrata/merge-policy` 状态失败，说明是 “Plan 020 must merge before plan 021”。这个顺序结果是预期的，不是这项缺陷。
- 根因: `ReadDirectoryChangesW` 发出时，`OVERLAPPED` 还在栈上的值里。把该值推进监视向量会移动这个结构。内核把完成状态写到旧地址，`GetOverlappedResult` 读到的是空副本。
- 影响: 一次真实的文件创建被报成 `source_failure`。监视线程随后停止。Windows 工作区检查失败。
- 修复计划: 先把目录放进向量，再在原地址发出读取。完成字节数也留在同一结构里。生产缓冲区仍是 16 KiB。实现于 `dc9d9e378f9f585929f6acfc18944411f1bbcc75`。
- 重测结果: `dc9d9e378f9f585929f6acfc18944411f1bbcc75` 上的通过不能关闭换基之后的这项缺陷。换基后的头 `2b0ad8d871dad905ea7fae551a2f9f69bb3b8386` 上，Windows Server 2022 的 `cargo test --locked --workspace` 通过。`windows_trace_records_metadata_without_content` 与另外 7 个跟踪测试一起通过。[Windows 作业](https://github.com/zemeng5208/winstrata/actions/runs/46066366972/job/140732532200)。同一作业里 `windows_file_watch_overflow_records_a_lost_gap` 也通过，这不重新打开 OI-018。本文件的 ERR-019 是计划 021 的 `OVERLAPPED` 缺陷。计划 022 把另一项服务控制管理器身份读取被拒绝的缺陷记为 [ERR-020](modules/strata-services.md#err-020)。本记录不替换那项缺陷。
- 当前状态: 已解决

<a id="err-037"></a>

## ERR-037

- Error ID: ERR-037
- 发现时间: 2026-12-11 15:07 +08:00，PR #46 复核期间。057 在 12 月 8 日也出现过相同的触发失败。
- 关联 PR: 计划 002 的合并策略，影响 057 和 058。所有者于 12 月 11 日批准在 058 内修复触发方式。
- 环境: 本公开仓库的 GitHub Actions，平台默认事件保护已启用。
- 复现方法: 新建或更新面向 main 的 PR，查看自动合并策略运行及新头提交的策略状态。
- 证据: PR #46 的运行 48731158931 和 48733590778 均以 startup_failure 结束，作业数为零。运行注解指出公开仓库默认事件保护阻止工作流。手动触发 main 策略前，该头提交没有策略状态。[失败运行](https://github.com/zemeng5208/winstrata/actions/runs/48733590778)。
- 根因: 原自动入口依赖 pull_request_target，GitHub 已在受影响的公开仓库中默认阻止该事件。[GitHub 事件策略](https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target#default-policy-for-pull_request_target)。
- 影响: PR 更新后可能缺少必需的 winstrata/merge-policy 状态，Windows 和 Linux 工作区测试仍正常运行。
- 修复计划: 零权限 PR 元数据通知唤醒受保护 main 的工作流。它通过 API 重新读取当前 PR、提交、阻断项与审批，再发布状态。通知不提供检出内容、产物或审批。
- 重测结果: 实际从 main 手动触发，原策略在 PR #46 正确发布草案阻断。九项本机策略测试通过，覆盖过期通知、fork 通知无 PR 列表、错误触发源、候选父提交及逐 SHA 所有者审批。[受保护 main 实测](https://github.com/zemeng5208/winstrata/actions/runs/48733925612)。
- 当前状态: 已在合并后的 main 通过 PR #47 验证并关闭。受保护 main 7652bdf 自动验证测试合并提交 22b06887eefdaeebb7f109b380be790fd8146b5d，并向头提交 b25031cd509e2975d257112dcadab9fc79d09fbb 发布 failure / PR is in draft。[只读通知](https://github.com/zemeng5208/winstrata/actions/runs/48737507154) · [自动策略](https://github.com/zemeng5208/winstrata/actions/runs/48737531052)。 [OI-064](OPEN_ITEMS.md#oi-064).

<a id="pr-047-policy-recheck"></a>

### #49 合并后的候选核验

2026-12-11 23:47 UTC，[主分支策略作业 48900621358](https://github.com/zemeng5208/winstrata/actions/runs/48900621358/job/150390413755) 已执行，但未能验证 #47 的测试合并提交。main 已推进至 `552b3dc`，PR 接口仍返回基于 `c40e1bf` 的 `d6e3486`。GitHub 延迟的具体原因未知。该次作业没有发布新状态。父提交检查按设计拒绝过期候选。[033 同步](STATUS.md#pr-033-after-060) 后重新请求包含当前两个父提交的候选。复验状态及候选身份记录在 [#47](https://github.com/zemeng5208/winstrata/pull/47)。保留草稿阻断。此前同类记录见 [OI-064](OPEN_ITEMS.md#oi-064)。

<a id="err-101"></a>

## ERR-101

2026-12-13 19:54 UTC，Linux 工作区准备[计划 066](../roadmap/PLAN.md#pr-066) 时，初稿追加 066 后运行 `node --test .github/scripts/merge-policy.test.mjs`，8/9 通过。真实路线图已有 67 行，测试仍固定为 66 行且以 065 结尾。此差异仅影响本地未提交的路线图检查。将 066 和后续文档计划 067 同步加入双语路线图和完整预期顺序，保留原有全部断言与实际策略。复测 9/9 通过，最终共 68 个计划。

<a id="err-102"></a>

## ERR-102

2026-12-13 20:29 UTC，[068](STATUS.md#pr-068)，Windows Server 2022、WebView2。[首轮检查](https://github.com/zemeng5208/winstrata/actions/runs/49159817381)打开设置 → 自身监控后误认为宿主一定是排序首行，导致误报。独立测试分支改为按名称定位宿主。[复测](https://github.com/zemeng5208/winstrata/actions/runs/49159989730)在 7 行中的第 6 行找到宿主，重新进入等操作均通过。产品与合并门禁未调整。

<a id="err-167"></a>

## ERR-167

- 2026-12-23 06:47:51 UTC · [085](STATUS.md#pr-085) · [#94](https://github.com/zemeng5208/winstrata/pull/94) · GitHub Actions · [策略日志](https://github.com/zemeng5208/winstrata/actions/runs/51269326010/job/158370055696).
- 用 `codex/085-process-modules` 提交标题以 `PR 085` 开头的变更。提交前只核对了计划顺序和标题，漏查了主线 `b5f403ae` 的 `planId` 对分支前缀的要求。策略任务正常结束并将该 PR 的 `winstrata/merge-policy` 标为失败，阻止合并。
- 已转回草稿，保留 `15d74ebe` 和全部验证。按同一计划从该提交建立 `pr/085-process-modules`，仅追加双语记录。提交前将标题编号、分支编号与路线图逐项比对。保留原策略和全部保护，待新候选、合并策略和实际主线复验。
- [#95](https://github.com/zemeng5208/winstrata/pull/95) 在 `b33437ab` 通过[原合并策略](https://github.com/zemeng5208/winstrata/actions/runs/51273431601)和普通合并。新候选与主线各 54 项通过，主线策略通过。[复核](STATUS.md#post-085)后关闭重复草稿 #94。

<a id="err-156"></a>

## ERR-156

- 2026-12-21 01:07:08 UTC · [081 / #89](STATUS.md#post-081) · GitHub Actions · [主线策略](https://github.com/zemeng5208/winstrata/actions/runs/50705229353/job/156463116889).
- 合并后 `main` 变为 `c5303f35`，原策略重新检查所有指向主线的 PR。日志点名并行的 [#90](https://github.com/zemeng5208/winstrata/pull/90)。API 和原始引用仍指向候选 `8934470d`，两父为 `9ecc0d8e` 和 `518aeb05`。第一父提交与主线不符。原有重试窗口未获得匹配候选，GitHub 刷新时机未知。
- 影响为合并后仓库策略任务失败，不能证明 #90 对新主线有效。#89 在合并前已经[通过独立策略](https://github.com/zemeng5208/winstrata/actions/runs/50704971114)。#90 已关闭，由 [#91](https://github.com/zemeng5208/winstrata/pull/91) 承接。后者合并后[新主线策略](https://github.com/zemeng5208/winstrata/actions/runs/50714650733)和[原任务复验](https://github.com/zemeng5208/winstrata/actions/runs/50705229353/job/156578560644)均通过。复跑读取当时受保护的主线 `f95ee21c`，未重现先前两个并行头的时序。保留初次失败。

<a id="err-132"></a>

## ERR-132

2026-12-15 14:37:37 UTC · [078](STATUS.md#pr-078) · Windows Server 2022 [独立诊断](https://github.com/zemeng5208/winstrata/actions/runs/49565157550)在编译前失败。Python 3.12 以 cp1252 打开包含中文注释的 UTF-8 文件 `core/src/files.rs`，在第 251 字节处报解码错误，两项探测未运行。仅在诊断分支指定 `python -X utf8`，[原任务复跑](https://github.com/zemeng5208/winstrata/actions/runs/49565495916)两项通过。未修改产品和门禁。
