# 网易云音源能力对照

此表取自实际检查的官方市场包 `manifest.json`。用于检查遗漏和版本漂移。每个动作的**宿主联通、页面接入、实机验证**分别记账。初始均待核验，已存在的部分调用也要回归。

| 项 | 基线值 |
| --- | --- |
| 包 / 逻辑提供方 | `org.meilox.source.netease` / `netease` |
| API / 包版本 | 2 / 0.1.23 |
| 取样包 SHA-256 | `89da08e05161c0f6a9218dee7a8f68e130f689e1027823cad532137a40937c48` |
| 标准能力 / 扩展 | 32 项 / 14 组共 97 项 |
| 搜索 / 收藏类型 | `track`、`album`、`artist`、`playlist` / `playlist`、`album`、`artist` |
| 会话字段 | `cookie`、`sessionType`。cookie 的身份字段名为 MUSIC_U，绝不输出字段值 |
| 申请的效果 | `files.pick`、`files.upload`、`sdk.call`、`web.auth`、`web.page`、`qr.scan`、`sms.compose` |
| 申请的 SDK | `netease.transport`、`netease.urs`、`netease.securityHeaders`、`netease.accountCaptcha`、`netease.ursPuzzle`、`netease.ursCaptcha`、`netease.history` |

与[源码仓库固定版 manifest](https://github.com/MeiloX/MeiloX-Netease-Source/blob/3397b037f2fab520e50c632aa7825c95897f756e/manifest.json) 的 0.1.28 有差异。后者新增 login.confirmPhoneReuseLogin、login.cancelPhoneReuseLogin，网络声明增加 y.music.163.com、clientlog3.music.163.com，链接域和 discardStorageKeys 也有变化。禁止把新声明补写到旧包。测试报告要记录实际包哈希，升级前列权限差异、核验下载来源与摘要，回归旧会话和撤销授权。

## 标准入口

| 任务 | 操作 |
| --- | --- |
| D11 | `links.resolve` |
| L10、D11 | `catalog.search`、`catalog.track`、`catalog.tracks` |
| D11 | `album.get`、`album.tracks` |
| D11 | `artist.get`、`artist.tracks`、`artist.albums` |
| L10、L12 | `playlist.get`、`playlist.tracks`、`playlist.create`、`playlist.update`、`playlist.delete`、`playlist.addTracks`、`playlist.removeTracks`、`playlist.reorderTracks` |
| D10 | `feed.home`、`feed.discover` |
| A10 | `account.get` |
| L10、L11 | `library.likedTracks`、`library.createdPlaylists`、`library.savedPlaylists`、`library.savedAlbums`、`library.followedArtists` |
| L11 | `track.liked`、`track.like` |
| L11 | `collection.saved`、`collection.save` |
| P10、P11 | `playback.resolve`、`playback.qualities` |
| B02 | `feature.invoke` |

## feature.invoke 扩展入口

每行第一列是 feature，第三列是 action。具体输入和结果以所装版本的 index.js 与类型定义为准。动作名相同也要连同 feature 校验。

| feature | 任务 | action |
| --- | --- | --- |
| web | A13 | `openPage` |
| messages | X10 | `privateConversations`、`officialConversations`、`privateMessages`、`sendPrivateText`、`messageContacts`、`sendPrivateResource` |
| together | X12 | `parseInvitation`、`invitationLink`、`listenTogetherStatus`、`createListenTogetherRoom`、`checkListenTogetherRoom`、`acceptListenTogetherRoom`、`reportListenTogetherCommand`、`listenTogetherPlayback`、`reportListenTogetherPlaylist`、`sendListenTogetherHeartbeat`、`endListenTogetherRoom` |
| recognition | X12 | `match` |
| playback | P11 | `alternateVersion` |
| account | L11 | `accountProfile`、`accountDetail`、`accountPlaylists`、`accountConnections`、`setArtistFollowed` |
| podcasts | D12 | `podcastHome`、`podcasts`、`podcastDetail`、`podcastProgram`、`podcastPrograms`、`subscribedPodcasts`、`createdPodcasts`、`setPodcastSubscribed`、`search` |
| discovery | D10、D11 | `searchCategories`、`searchDiscovery`、`dailySongs`、`homePlayback`、`personalRadio`、`cloudShuffle`、`shuffleInput`、`shufflePolicy`、`privateFmModes`、`intelligence`、`topLists`、`playlistCategories`、`searchSuggestions`、`searchHot` |
| security | X13 | `summary`、`musician`、`phoneBinding`、`beginPhoneBinding`、`sendPhoneBindingCode`、`submitPhoneBindingCode`、`confirmPhoneBinding`、`devices`、`authorizations`、`removeDevice`、`revokeAuthorization`、`sendDeviceVerificationCode`、`bindings`、`protection` |
| cloud | X11 | `cloudSongs`、`deleteCloudSong`、`uploadCloudSong` |
| stats | D12 | `userPlayRecords`、`listeningStatsSummary`、`listeningStatsReport`、`listeningStatsYears`、`recentSongs` |
| history | D12 | `recordPlaybackStart`、`recordPlaybackDuration` |
| social | X10 | `shareLink`、`shareToTimeline`、`songWiki`、`comments`、`floorComments`、`sendComment`、`likeComment` |
| login | A10～A13、X13 | `parsePcQr`、`exportSession`、`sessionState`、`logout`、`importCookie`、`webLogin`、`loginWithMobilePassword`、`loginWithUpSms`、`accountProfile`、`qrKey`、`qrStatus`、`pcQrLogin`、`preparePcQrLoginSecurity`、`markPcQrScanned`、`authorizePcQrLogin`、`cancelPcQrLogin`、`requestMobileSmsCode`、`loginWithMobileSms` |

## Linux 支持判定

- 必须同时满足包声明、用户授权、宿主实现、会话类型和业务权限。以服务实际结果为准，缺失的条件在设置中可诊断。
- 登录页只启用已经验证的方式。exportSession 不出现在普通 UI，也不能作为跨窗口同步手段。importCookie 仅作为明确选择的安全迁移需求评估，主流程不得依赖它。
- PC 扫码授权、手机专有 SDK、短信代发、设备撤销、敏感账号修改各自隔离评审。Linux 无可靠实现时标为平台受限并提供经批准的官方渠道，保留差距记录。
- 本包未声明 lyrics.get。歌词应由独立解析与来源链处理。离线下载取决于每条音频资源的策略，不能凭播放成功推断可下载。
- 每次更新按 `包版本 | feature.action 或 operation | 宿主支持 | UI 路由 | 所需会话与授权 | 用例 ID | 实测结果 | 限制` 记录差异，新增动作默认关闭。
