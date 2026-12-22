# 登录后的产品功能与数据流

本页规定从用户点击到服务器结果的行为。[完整操作名](netease-inventory.md)用于核对版本。表内 login、discovery、account、messages 等分组通过 feature.invoke 调用，其余标准操作按[类型定义](../../fixtures/plugins/source-plugin.d.ts)执行。一个可见入口必须有真实行为、可解释的失败结果及返回路径。

## 登录后第一屏

| 时点 | core 发起的工作 | 界面反馈 |
| --- | --- | --- |
| account.get 成功 | 发布身份与修订，取消游客旧请求，切换缓存分区 | 左下角显示服务端昵称、头像或缺图占位。账号页显示消息、云盘、下载、设置、退出 |
| 首批 | 优先打开用户发起登录前的目标。请求喜欢歌曲索引、自建歌单、收藏歌单首批 | 每区单独加载，先回来的先展示。失败可局部重试，真实空结果再提示添加音乐 |
| 下一批 | 首页 feed.home、发现 feed.discover、最近歌曲，按能力与可见性延迟加载专辑、歌手、播客 | 不用等待全部接口成功。当前账号无内容时不填样例。首页具体顺序见[桌面规格](melox-desktop.md) |
| 后续 | 进入页面、手动刷新、写入成功或账户变化时按影响范围失效 | 已加载同账号旧数据可标明更新中，跨账号必须先清空。切回页面保留滚动、筛选和选中项 |

## L10　第一条个人音乐路径

1. “我喜欢的音乐”先请求 `library.likedTracks`。PageRequest 传 offset、limit，按支持附加 metadataOnly 和 metadataLimit。首批建议 30 条。兼容 Page 与 PlaylistSnapshot，分别按 hasMore/nextCursor 或完整 trackIds 建索引。
2. “歌单”区分 `library.createdPlaylists` 与 `library.savedPlaylists`。分组独立分页，显示标题、封面、创建者和可用的歌曲数。用 ID 和归属识别喜欢歌单，禁止按中文名称猜测。空收藏、私密不可访问与网络失败分别显示。
3. 点击卡片打开 `playlist.get`。保留完整 trackIds 与已补全 tracks。缺失元数据按 manifest 的 catalogBatchSize 分批 `catalog.tracks`，不支持时使用 `playlist.tracks` 分页。按原索引回填，不可用项灰显说明，保留重复歌曲和当前位置。
4. 点击行、播放全部、随机播放、下一首播放、加入队列都携带上下文与目标行。页面仅加载 30 首也能播放后续内容。长歌单不把全部 DTO 每帧推送给 UI。
5. 同页请求合并，后端明确 hasMore=false 时结束。下一游标重复、空页声称有下一页、偏移不推进时停止并给可重试提示。翻页失败保留已有内容，重试原页。只去除重复请求带来的重叠，不去掉列表内合法重复曲目。

## L11、L12　收藏、资料和歌单管理

| 操作 | 接口与业务规则 | 成功与失败如何核验 |
| --- | --- | --- |
| 喜欢与取消喜欢 | track.liked 读取，track.like 写入目标布尔值。同一曲目一次只允许一个写入，后续操作合并到最终意图 | 当前歌曲、搜索、详情、喜欢页与计数同步。失败回滚，超时先重查，刷新和重启后仍正确 |
| 收藏歌单、专辑，关注歌手 | collection.saved / collection.save，library.savedAlbums / library.followedArtists，按需 account.setArtistFollowed | 确认具体类型和权限，避免一次点击双重提交。取消后对应库移除，当前详情可正常返回 |
| 个人与他人主页 | account.accountProfile、accountDetail、accountPlaylists、accountConnections | 按真实公开字段显示资料、歌单、关注与粉丝。隐私拒绝不显示为 0。访问他人主页绝不切换当前账号 |
| 创建与编辑 | playlist.create / update。约束标题、可选描述与隐私，点击一次提交一次 | 使用服务端返回的 ID 后再导航，冲突保留草稿。只允许 editableActions 中支持的编辑 |
| 增删与排序 | playlist.addTracks / removeTracks / reorderTracks | 重排基于完整有序 ID 列表。先核对版本，失败恢复原顺序。服务端不支持精确删除重复项时说明限制 |
| 删除 | playlist.delete，只对可删除歌单展示，确认中包含歌单名 | 删除后返回列表并刷新。区分删除自建与取消收藏。测试仅操作专用测试歌单 |

## D10～D12　发现、搜索与历史

| 页面 | 数据和交互 | 完成判据 |
| --- | --- | --- |
| 首页快捷操作 | discovery.dailySongs、homePlayback、personalRadio、privateFmModes、intelligence 等，逐项核对实际参数 | 每日推荐按账号和服务日期刷新。漫游接近队尾补充，切换场景取消补充。心动模式缺种子时给出条件 |
| 热歌、私人雷达、相似歌曲 | 优先使用 feed.home、榜单或经核实的专属入口 | 逐个确认服务映射。缺接口记差异，禁止用同一歌单冒充多个入口 |
| 发现 | feed.discover、discovery.topLists、playlistCategories 和分类分页 | 新歌、排行榜、热门歌手等按可得数据展示，分类切换重置分页，卡片点开详情与直接播放分离 |
| 搜索 | discovery.searchHot、searchSuggestions、searchDiscovery、searchCategories 与 catalog.search | 歌曲、歌单、专辑、歌手分栏。支持输入法组合、清空、建议、加载更多、无结果、错误与历史清除。仅最新请求可见 |
| 详情与分享链接 | links.resolve、catalog.track、album.get/tracks、artist.get/tracks/albums、social.songWiki | 只处理允许的链接。歌手和专辑相互可达，返回保留来源。详情可播放、收藏、查看评论或给实际限制 |
| 最近播放与统计 | stats.recentSongs、userPlayRecords、listeningStats*，history.recordPlaybackStart / Duration | 明确区分本地和云端。仅在用户允许时报告真实播放时长，暂停、拖动、重复结束不能多计，失败独立处理 |
| 播客 | podcasts 分组中的首页、搜索、订阅、详情、节目与节目列表 | 发现与已订阅列表分开。节目可播、续播、取消订阅。以插件实际资源类型处理，不强制转换成歌曲 |

## P10～P12　播放体验

- 底栏、详情、右侧队列、沉浸页、迷你窗和 MPRIS 都调用同一 core。下一首播放、追加、跳转、拖动、移除、清空、单曲循环、顺序和随机采用同一套队列规则。删除当前项后按剩余顺序推进，空队列停止。随机切换保留正在播放条目。
- 区分音源、用户偏好、实际音质和可用权限。音质选择按 playback.qualities，实际显示以解析结果为准。无法播放给明确原因，不以静音或模拟时钟掩盖。替代版本要求用户可识别具体版本，禁止自动把翻唱标为原唱。
- 歌词独立于网易云音源能力。优先已匹配本地旁挂或缓存，再查已授权来源。以 ID、歌名、艺人、时长核对，歧义可手动选择。处理 TTML、YRC、QRC、LRC、翻译、音译、逐字时间、纯音乐和无歌词。点击歌词跳转，手动滚动可恢复跟随，切歌清空旧高亮。
- 本地音乐始终可用。文件夹选择、增量扫描、重复路径、文件消失、外盘卸载、中文路径、无标签、封面与旁挂歌词都要回归。移除索引不删除文件。账号退出不破坏本地队列中仍有权限的内容。

## X10～X13　扩展功能与限制

| 任务 | 交付与失败规则 |
| --- | --- |
| X10 | social.comments、floorComments、likeComment、sendComment 与分享。支持分页、回复对象、发送中和失败重试。messages 的会话、官方通知、联系人、历史和文本/资源私信区分未读与已读。发送和公开分享必须由用户明确触发，敏感内容不得进入日志 |
| X11 | cloud.cloudSongs 分页、播放、上传、删除。文件选择返回一次性句柄，把读取范围限制在用户选择的文件。上传显示进度、取消、冲突和配额，删除二次确认。下载仅对策略允许且用户有权保存的资源开放，支持暂停、恢复、校验、失败清理和空间不足 |
| X12 | together 全过程覆盖创建、邀请、加入、心跳、队列/进度同步、失联、终止。测试两台已授权设备。识曲须显式授权、显示采集中和停止入口，取消即释放输入设备。对未支持的来源和采集能力给出真实限制 |
| X13 | 逐项核实 security、手机号登录、PC 授权与认证类型。资料读取和敏感操作分开。绝不自动发码、改绑、移除设备、撤销授权或导出会话。未具备可信宿主能力时记录平台差异 |

每个页面至少覆盖首次加载、已有数据刷新、真实空状态、离线、服务拒绝、会话失效、取消及重试。可恢复状态保留可用内容和用户输入，已失效的私人内容必须立即隐藏。
