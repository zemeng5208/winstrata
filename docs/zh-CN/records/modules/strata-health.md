# 自身诊断工程记录

[English](../../../records/modules/strata-health.md) · [全局错误](../ERRORS.md) · [架构](../../architecture/HEALTH.md)

<a id="err-090"></a>

## ERR-090

- Error ID: ERR-090
- 发现时间: 2026-12-12 08:12 UTC
- 关联 PR: [034](../STATUS.md#pr-034) · [#51](https://github.com/zemeng5208/winstrata/pull/51)
- 环境: Windows Server 2022 · Rust 1.100.0 · `a2674e1` · [GitHub Actions](https://github.com/zemeng5208/winstrata/actions/runs/48950782621/job/150557215107)
- 复现方法: 并行运行 `cargo test --locked -p winstrata-strata-health --test diagnose -- --test-threads=2`。旧实现依赖时钟分辨率，故障为间歇性。
- 证据: 两个依赖查询修复已通过原生测试。随后健康插件的缺失实现用例在 `diagnose.rs:32` 创建目录时收到 Windows 183（AlreadyExists）。同进程另一个健康用例通过。
- 根因: 同一进程的测试可以读到相同时间戳。旧实现直接用进程号和时间创建目录，命名冲突时没有重新分配。实际冲突目录的创建者未知。另见 [ERR-046](strata-trust.md#err-046)。
- 影响: 测试在宿主启动前失败，Windows 未跑完全量。未观测到产品数据受影响。
- 修复计划: 用进程内原子序号配合排他创建。仅遇到已占用名称才换名，最多尝试 128 次。释放宿主后只清理本用例成功创建的目录。保留并行执行和全部原有断言。
- 重测结果: 在 Debian 上每轮预先占用序号 0 并放入标记文件，双线程连续运行 16 轮。32 项通过，16 份原文件均保留，没有遗留新目录。组合预检还通过五项自身诊断测试和 MSVC 全目标检查。
- 当前状态: 已修复并在本机复测，Windows 实际候选结果见 [#51](https://github.com/zemeng5208/winstrata/pull/51/checks)。
