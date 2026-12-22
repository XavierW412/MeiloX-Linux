# MeiloX-Linux 开发交接

**产品目标**　Linux 用户首次打开即可找到网易云登录入口，登录后能浏览和管理自己的音乐、听歌、看歌词、重启继续使用。桌面外观按 [youshen2/MeloX 的 macOS 客户端](https://github.com/youshen2/MeloX/tree/473b1d1442c3f3dca56a8d37b729afa42b2cb374/MeloXDesktop) 逐页复刻。保留 Rust + Tauri、多音源插件和离线本地音乐。

**第一件要交付给用户的东西**　干净配置启动 → 获得官方网易云音源 → 左下角登录 → 手机扫码授权 → 显示真实头像和昵称 → 打开“我喜欢的音乐”、我创建的歌单及我收藏的歌单 → 从详情播放一首有权限的歌 → 切歌、暂停、拖动 → 退出程序再进入仍能访问同一账号 → 退出登录后看不到上一个账号的内容。以上在同一个 Linux 发布构建完成。匿名搜索、输入 Cookie、模拟账号、能打开网页或播放器在计时都不足以证明通过。

## 接手顺序

1. 先读 [工程规则](../AGENTS.md)、[当前差距与参考代码](references.md)，核对本地 HEAD、未提交修改和音源包版本。已有修改留在原位，按实际行为评估。
2. 打开 [执行计划](roadmap/delivery.md)，从最早缺少证据的任务开始。任务 ID 贯穿文档，依赖列给出先后关系。
3. 实现前对照 [Rust 与桌面契约](architecture/account-playback.md)、[网易云登录与会话](specs/netease-session.md)、[登录后产品功能](specs/netease-product.md) 和 [音源动作清单](specs/netease-inventory.md)。先落实真实音源的请求、回调及失败语义。
4. 每页同时对照 [MeloX Desktop 复刻规格](specs/melox-desktop.md)。先做对应页面的尺寸标注和状态原型，再接真实数据。主流程交付时就要有原版导航、账号入口、歌单和播放条。
5. 逐项执行 [验收矩阵与交接模板](roadmap/verification-matrix.md)。把每次执行记录放到 `docs/roadmap/runs/<日期>-<任务ID>.md`，仅在有证据后更新 [里程碑](roadmap/milestones.md)。本批文档只定义待开发工作。

## 参考优先级

| 决策 | 依据 |
| --- | --- |
| 业务功能、插件宿主行为 | Android [MeiloX/MeiloX](https://github.com/MeiloX/MeiloX/tree/2410e58c1219015734626e0a05ef559e3f0a6180) 与 [官方网易云音源](https://github.com/MeiloX/MeiloX-Netease-Source/tree/3397b037f2fab520e50c632aa7825c95897f756e)，行为按实际安装的发布包复核 |
| 登录与登录后刷新细节 | 同级目录 Melodia 的桌面实现补充，具体路径见参考索引 |
| 视觉、页面组织和交互 | MeloXDesktop 及它调用的 MeloXShared，按固定提交和原版桌面截图对照。旧设计稿冲突处采用新版复刻规格 |
| 工程边界、安全、依赖 | 本仓库 AGENTS.md 与 [现有 ADR](adr/0001-tech-stack-tauri-rust.md)。跨平台细节写入差异表，不能直接照搬 Swift 的整数 ID、凭据存放或 Android 私有 SDK |

## 可直接交给下一位 AI 的任务

> 先读 AGENTS.md 和 docs/README.md，按 docs/roadmap/delivery.md 逐项交付。检查未提交修改，先完成 B00，沿 R1 的依赖顺序打通网易云真实账号闭环。给出本次任务 ID、改动路径、测试和风险后按授权执行。每次做出一个从真实数据到界面的可测结果，参考 docs/specs/melox-desktop.md 核对相应桌面原版页面。禁止用静态样例、通用配置框或模拟测试替代实机验收。遇到必须由账号主人扫码的步骤，准备好本机窗口并标明待人工授权，继续其余可独立验证的工作。不要索要或记录凭据。结束时执行仓库检查，按验收模板留存脱敏证据、剩余阻塞和下一任务。未经要求不提交、不推送。

后续会话可以只指定任务 ID，例如“继续 L11，读取上一次验收记录，检查依赖后完成此任务及其回归”。任务可由不同 AI 接力。共用 DTO、IPC、存储迁移和入口路由须先约定唯一修改者，避免同文件并发覆盖。
