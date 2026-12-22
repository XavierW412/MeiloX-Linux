# 账号、媒体库和播放的目标架构

本页是拟实现的接口约定。已有路径和缺口见[交接基线](../references.md)，不能假定下列命令或类型已存在。沿用[工程边界](../../AGENTS.md)，新增公开接口前与现有 ContentRef、Track、AppFacade 等对齐。

## 一次请求的生命周期

```text
React 发出用户意图
  → Tauri 校验调用窗口，转给 core
  → core 短时读取当前实例、权限、账号、请求代次
  → 独立任务执行 QuickJS / 网络 / 音频准备
  → core 再核对归属、修订和请求顺序
  → storage 提交有效结果，core 更新唯一状态
  → Tauri 转发类型化事件，React 渲染
```

- model 定义字符串身份、数据页、会话摘要和错误。core 负责路由、账号、缓存、播放、队列、取消、提交顺序。plugin 负责包和运行时、网络策略、效果校验和凭据封装。storage 负责事务、版本与持久化。audio 负责流、解码、设备时钟。lyrics 负责解析与时间轴。platform 负责系统集成。
- Tauri 只做窗口、命令转发、受限协议、系统事件和经授权的宿主交互。新增 React 组件可持有焦点、筛选输入、弹窗展开和拖动预览。不得由定时器自行决定已登录、当前曲目、收藏成功或播放进度。
- 先拆 `with_facade` 慢操作。短锁取快照，释放后做 I/O，短锁比较并提交。SQLite 连接按现有线程约束归属专用执行上下文。不要跨网络、设备等待、弹窗或回调持有主锁。切歌、暂停、停止优先于分页与封面。

## 身份与一致性

| 对象 | 标识或归属 | 规则 |
| --- | --- | --- |
| 内容 | provider_id + content_id，附内容类型 | 两者均为不透明字符串，保留前导零和超长 ID。歌曲归属与实际播放源分别记录 |
| 插件 | package_id + instance_id + source_revision | provider_id 如 netease，包名如 org.meilox.source.netease。实例和包不可互换。同提供方多实例必须显式选路 |
| 登录 | 插件归属 + session_epoch + attempt_id | 身份核验成功前只使用候选上下文。更新、退出、切换使旧代次失效，检查与提交必须原子化 |
| 个人数据 | 实例 + 账号二元身份 + 数据类型 + 筛选/游标 + 版本 | 游客单独分区。含个人标记的搜索、推荐、历史、私信、队列、头像和封面访问权也要隔离 |
| 播放 | queue_revision + queue_entry_id + playback_request_id | 同歌可重复，每次入队有独立条目标识。只有当前请求能切换音频或推进队列 |
| 页面 | 路由 + 查询参数 + request_id + session_epoch | 旧查询不覆盖新查询。卸载页面可取消订阅，无效结果不写活动缓存 |

持久化先核对 plugin_kv、installed_sources、queue_snapshots 和现有 vault。把公开设置、加密会话与账号缓存分开。密钥优先经 Linux Secret Service 等已审查方案管理，无法安全持久化时明确提供仅本次使用。禁止敏感明文降级。旧密文读取、重封装、写入失败、崩溃重启及退出清理必须可测。若涉及数据库结构变更，单独提交方案、旧版样例、恢复办法与授权请求。禁止静默重建库、覆盖本地音乐和清空全部队列。

## IPC 草案

以下命名表达职责，优先复用现有等价命令，开工时固定 Rust 序列化样例和 TypeScript 契约测试。React 不得任意构造脚本、HTTP 请求、宿主效果或 storage。

| 命令族 | 参数要点 | 安全返回值或事件 |
| --- | --- | --- |
| bootstrap、list_sources | 窗口身份 | 播放、队列版本、音源、可用能力、会话摘要和状态序号 |
| ensure_source、start_login、cancel_login、logout | 已验证实例、方式、短期尝试句柄 | login_changed 含阶段、可显示二维码句柄、过期时间、可重试错误。session_changed 仅公开状态和 AccountSummary |
| list_library、get_playlist、list_tracks、search、load_feed | 内容引用、范围、PageRequest、请求号 | 分页摘要、总数可选、下一游标和版本。详情引用与有序曲目窗口分开 |
| set_liked、set_saved、edit_playlist | 目标值与目标引用、预期修订、客户端操作号 | 成功后 library_changed 含受影响引用，失败后恢复或标记待刷新 |
| play_context、queue_edit、seek、set_volume、transport | 内容上下文引用、行定位或条目 ID、目标位置/动作 | playback_changed、queue_changed、position_changed 分开。位置事件不带整队列 |
| load_lyrics、load_detail、load_messages 等 | 类型化资源引用、页或游标 | 每类专用 DTO。只下发渲染需要的数据，封面用受控 meilox-art 协议 |

先注册事件监听再取快照。快照和事件均带可排序版本。丢弃旧版本，检测缺口时重拉快照。断开、窗口关闭或 React 严格模式重挂载后不留重复监听。跨窗口共享一份 core；登录使用独立受限窗口，认证事件只给授权发起窗口。

## 插件执行边界

1. 调用前检查 API、operation、feature/action、当前许可和支持矩阵。API 1 回归保留。每次求值和 onResponse 注入新的 256 字节安全随机池。核对 context.account.userId 与已验证身份一致。
2. 将直接结果、带 storage 结果、request/state、hostEffect/continuation、分页 cursor 逐类解析。不能把中间结果当最终成功。仅声明允许并发的只读操作可并发，readOnlyStorage 模式拒绝存储变化。其他写入按实例串行，不能用旧快照覆盖刷新后的授权。
3. 按[宿主限制](../specs/source-plugin-api-v2.md)执行 32 MiB 堆、1 MiB 栈、单次求值 3 秒、单操作 20 秒、最多 4 次 HTTP 跳转计数，首次请求、重定向、onResponse 后续请求共同计数。每跳重新检查 HTTPS 443、清单域、地址与跨域头。每轮用户交互前释放运行时，使用短期受控续调，不能靠续调清零同一操作的网络预算。
4. 对照 Android SourceFeatureExecutor 的最多 8 次效果处理，给每步绑定实例、包修订、会话、动作、窗口、截止时间和一次性 token。拒绝外部伪造的 $continuation、重放和错窗返回。source.continue 也受限。具体网页流程见[登录契约](../specs/netease-session.md)。
5. 排查网易云 400 时，先固定包与无敏感信息的合成请求。依次对比插件生成的 mode、路径、请求方法、字段类型、序列化、Content-Type、宿主转换后的请求与 onResponse 返回结构。对 api、weapi、eapi 使用已授权的兼容测试向量，核对 HTTP 状态与 JSON 业务码，单独覆盖重复 Set-Cookie 和 status=0。只有复现和对照测试支持时才更改编码。禁止输出 Cookie、令牌、完整请求或签名 URL。
6. 未声明的 effect 和不支持的 SDK 按契约返回 PERMISSION_DENIED 或 UNSUPPORTED。不得绕过验证、扩大域权限或把失败伪装为成功。对每一项变更运行 [offline-mock](../../fixtures/plugins/offline-mock.meisource) 与所选官方包的离线及在线测试。

## 播放链

1. core 从播放上下文建立有序队列，保留行号、重复项和缺失占位。用户点第 n 行立即优先补齐该行和邻近元数据。查 playback.qualities，按用户偏好和服务允许的音质调用 playback.resolve。处理 cursor、过期时间与资源策略。仅对明确可恢复的地址过期重新解析一次。
2. Rust 网络层验证资源和跳转，使用有界缓冲，按服务支持实现分段读取、背压和 seek。NO_STORE 仅在内存使用，禁止临时文件、缓存和下载。策略缺失按保守方式处理。不得把媒体 URL、授权头、音频或图片 Base64 暴露给 UI。
3. audio 以实际设备输出时钟确认播放。状态至少覆盖准备、缓冲、播放、暂停、结束、失败、停止。seek 先清旧缓冲并等待新位置确认。设备丢失明确提示恢复动作。旧解码线程、旧结束事件和排队结果均校验请求号。
4. 自然结束只推进一次。连续不可播最多尝试当前队列一轮，给出原因并停止。手选无权曲目显示原因，禁止绕过权益。重启仅恢复合法条目和位置，重新解析短效地址，默认暂停。
5. 失败给 UI 稳定错误码、可重试性、简短原因和脱敏追踪号。区分未登录、已过期、需验证、权限不足、无资源、网络/超时、响应错误、插件缺失、平台不支持、解码或设备异常。用户取消不弹通用失败。写操作超时先重读权威状态，禁止自动重复提交。
