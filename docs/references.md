# 当前可用性与源码索引

## 本地交接基线

编写时 main 的 HEAD 为 `06d35d5764dfff3a2cfae65cf358c5d9c69cb1ac`。下表基于当时**含未提交修改的工作树**。Git 工作树中已有 27 个代码相关已跟踪文件（`apps/` 与 `crates/`）及配套文档更新，另有未跟踪的 `crates/meilox-plugin/src/media.rs` 与本批新增交接文档（`docs/README.md` 等）。仅检出 HEAD 会缺少这些修改。接手 B00 时先保存文件清单和差异摘要，尤其确认未跟踪文件随工作区完整保留。

| 先读的文件与符号 | 目前能看到的行为 | 缺口与处理 |
| --- | --- | --- |
| [App.tsx](../apps/desktop/src/App.tsx)、[侧栏](../apps/desktop/src/features/navigation/GlassSidebar.tsx)、[音源界面](../apps/desktop/src/features/sources/SourcesMarketplaceView.tsx) | 首页引导、搜索、本地与插件配置、底部播放器 | 缺账号入口和个人数据页。首启不应要求用户理解插件、录入 Cookie 或手填路径 |
| [IPC](../apps/desktop/src-tauri/src/main.rs) 的 with_facade、[前端桥](../apps/desktop/src/api/bridge.ts) | 手写命令和状态转发，部分工作移到阻塞线程 | 持有全局 facade 锁执行慢操作，等待网络时控制也可能阻塞。引导快照缺账号，网页回调未闭环 |
| [AppFacade](../crates/meilox-core/src/lib.rs) 的 search_source、load_invocation_context | IPC 主要走歌曲搜索首批，账号上下文 account_user_id 为空 | 无已验证身份、分页媒体库、账户隔离及登录后刷新链路 |
| [runtime](../crates/meilox-plugin/src/runtime.rs)、[manifest](../crates/meilox-plugin/src/manifest.rs)、[network](../crates/meilox-plugin/src/network.rs)、[codec](../crates/meilox-plugin/src/codec.rs) | QuickJS、请求与 onResponse、结果与 storage、部分网络适配 | 缺客户端可用的 feature.invoke 调度、权限效果与续调闭环。需要逐跳验证重定向、响应头和传输行为 |
| [存储](../crates/meilox-storage/src/lib.rs)、[凭据库](../crates/meilox-plugin/src/vault.rs) | 已有 plugin_kv、队列快照、曲库等。凭据库含密钥文件与旧数据兼容路径 | 尚无完整的账号分区、切换与退出失效约束。旧配置不可直接认作登录成功 |
| [音频](../crates/meilox-audio/src/engine.rs)、AppFacade 的 play_plugin_audio、工作树 media.rs | 已有本地播放与线上资源处理尝试，整曲缓冲再用临时文件，存在 128 MiB、45 秒边界 | 首音延迟、取消、首选音质硬编码、NO_STORE 落盘风险和授权后实播均需查验 |
| [播放器](../apps/desktop/src/features/player/FullscreenPlayer.tsx)、[歌词](../apps/desktop/src/features/lyrics/KaraokeLyricsView.tsx)、[样式](../apps/desktop/src/styles/liquid-glass.css) | 有弹层、底栏和歌词展示基础 | 需要原版比例、浏览时的右栏、沉浸页、单一播放状态与真实歌词来源 |

前序调试记录只作复现线索。曾有本地 WAV 输出、QQ / 酷狗公开检索有结果而播放要求授权、网易云匿名检索返回业务码 400、AppImage 打包失败等现象。没有真实网易云账号闭环通过记录。旧 deb、离线 fixture 和历史绿色测试结果不能用作新版交付凭据。首先复测并记下**本次**音源、程序、网络与返回类型，勿把业务码 400 直接归因于某个编码错误。

## 功能实现参考

[Android 主工程，固定提交 2410e58](https://github.com/MeiloX/MeiloX/tree/2410e58c1219015734626e0a05ef559e3f0a6180/app/src/main/java/com/ljyh/mei) 下列 Kotlin 路径相对于 `app/src/main/java/com/ljyh/mei/`。按调用链阅读，复用行为及边界测试思路。

| 任务 | Kotlin 定位 | 在 Linux 侧要回答的问题 |
| --- | --- | --- |
| B01、B02 | [source/core](https://github.com/MeiloX/MeiloX/tree/2410e58c1219015734626e0a05ef559e3f0a6180/app/src/main/java/com/ljyh/mei/source/core) 下 ProviderRegistry、SourceRouter、SourceFeatureClient、SourceFeatureExecutor | 选哪个实例，如何拒绝未声明动作，如何使过期回调无效 |
| B02、A10、A11 | [source/script](https://github.com/MeiloX/MeiloX/tree/2410e58c1219015734626e0a05ef559e3f0a6180/app/src/main/java/com/ljyh/mei/source/script) 下 ScriptRuntime、ScriptMusicProvider、PluginRevisionGate、PluginSecretStore、SourceQrLoginProtocol | 哪些会话写入合法，如何绑定插件修订和单次操作，通用二维码与网易云专用协议有何差别 |
| A11、A13 | ui/screen/account/NeteaseLoginScreen、NeteaseFeatureSession，ui/screen/source/SourceQrLogin、SourceWebEffectHost，source/platform/SourceWebEffects | 登录窗口生命周期、授权结果归属、状态刷新、取消 |
| L10、L11、D10 | source/shared/SharedOnlineRepository、SourceOnlineParser，source/core/SourceTrackFavorites、SourceMutationCoordinator、SourceHomeFeedCache | 分页、解析、缓存归属、操作后多页面如何同步 |
| P10、P12 | source/core/PlaybackResolver，source/script/ScriptAudioDataSource，source/lyrics/LyricRepository、NeteaseCloudLyricClient | 曲目身份与音频地址如何分离，独立歌词如何匹配 |
| X10、X12 | source/shared/SourceSocialRepository、SourceTogetherRepository、SourceFeatureData | 评论、分享、多人会话的输入、阶段和终止条件 |

[官方网易云插件 3397b03](https://github.com/MeiloX/MeiloX-Netease-Source/tree/3397b037f2fab520e50c632aa7825c95897f756e) 按 manifest.json → [src/core.js](https://github.com/MeiloX/MeiloX-Netease-Source/blob/3397b037f2fab520e50c632aa7825c95897f756e/src/core.js) → [features.js](https://github.com/MeiloX/MeiloX-Netease-Source/blob/3397b037f2fab520e50c632aa7825c95897f756e/src/features.js) → [effects.js](https://github.com/MeiloX/MeiloX-Netease-Source/blob/3397b037f2fab520e50c632aa7825c95897f756e/src/effects.js) → [protocol.js](https://github.com/MeiloX/MeiloX-Netease-Source/blob/3397b037f2fab520e50c632aa7825c95897f756e/src/protocol.js) 阅读。先用发布包内 index.js 对照差异，查看 featureParams、qrStatus、webAuth、sessionAccount、wireRequest 和 storage 提交时机。宿主契约参照[本地类型定义](../fixtures/plugins/source-plugin.d.ts)和 [Android 规范目录](https://github.com/MeiloX/MeiloX/tree/2410e58c1219015734626e0a05ef559e3f0a6180/docs)。

**补充参考**　同级 `../Melodia`，本地版本 [5415ff5](https://github.com/rinchao0721/Melodia/tree/5415ff521fd969b363c09d0ebe3d2c8aac6b95f2)。在 `shared/src/commonMain/kotlin/com/lin0721/linmusic/` 下查 `core/auth/{LoginViewModel,AuthRepositoryImpl,SyncProfileAfterLoginUseCase}.kt`，核对取码、轮询停止与登录后资料刷新。再查 `feature/{home/ui/HomeViewModel,library/ui/LibraryViewModel,player/ui/PlayerViewModel}.kt`。桌面弹窗可追 `desktopApp/src/main/kotlin/com/lin0721/linmusic/desktop/{ui/login/LoginDialog,platform/DesktopWebViewLoginManager}.kt`。不要把直接持有 Cookie 的 UI 写法照搬进 React。

## 外观参考

原版 [MeloXDesktop](https://github.com/youshen2/MeloX/tree/473b1d1442c3f3dca56a8d37b729afa42b2cb374/MeloXDesktop) 负责桌面布局，[MeloXShared/Account](https://github.com/youshen2/MeloX/tree/473b1d1442c3f3dca56a8d37b729afa42b2cb374/MeloXShared/Account) 提供登录内容。页面到 Swift 的定位、官方图链接及 Linux 偏差记录见[复刻规格](specs/melox-desktop.md)。参考仓库不作为本工程运行依赖。复用代码或资源前逐项复核许可、来源和署名，保留必要 notices，禁止打入受限字体、私有 SDK 或用户数据。
