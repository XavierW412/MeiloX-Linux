import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import * as bridge from './api/bridge';
import { usePlayerStore } from './stores/usePlayerStore';
import { DesktopLyricsWindow } from './windows/DesktopLyricsWindow';

vi.mock('./api/bridge', async (importOriginal) => ({
  ...await importOriginal<typeof bridge>(),
  fetchBootstrapState: vi.fn(),
  fetchPlaybackState: vi.fn(),
  subscribePlaybackState: vi.fn(async () => () => {}),
  subscribeSessionState: vi.fn(async () => () => {}),
  subscribeLoginState: vi.fn(async () => () => {}),
  startQrLoginIpc: vi.fn(),
  cancelQrLoginIpc: vi.fn(async () => null),
  getQrLoginStateIpc: vi.fn(),
  startWebLoginIpc: vi.fn(async () => 'web-auth-1'),
  cancelWebLoginIpc: vi.fn(async () => {}),
  recheckSourceSessionIpc: vi.fn(async () => null),
  listLikedTracksIpc: vi.fn(),
  listUserPlaylistsIpc: vi.fn(),
  getPlaylistDetailIpc: vi.fn(),
  hydratePlaylistTracksIpc: vi.fn(),
  listSavedAlbumsIpc: vi.fn(async () => ({ items: [], hasMore: false, nextOffset: 0 })),
  listFollowedArtistsIpc: vi.fn(async () => ({ items: [], hasMore: false, nextOffset: 0 })),
  isCollectionSavedIpc: vi.fn(async () => false),
  setCollectionSavedIpc: vi.fn(async (_p, _t, _id, saved) => saved),
  setTrackLikedIpc: vi.fn(async (_p, _id, liked) => liked),
  createPlaylistIpc: vi.fn(),
  getHomeFeedIpc: vi.fn(async () => ({ sections: [], categories: [], hasMore: false })),
  getDiscoverFeedIpc: vi.fn(async () => ({ sections: [], categories: [], hasMore: false })),
  getDiscoveryToplistsIpc: vi.fn(async () => []),
  searchCatalogIpc: vi.fn(),
  getSearchHotIpc: vi.fn(async () => ['晴天']),
  getSearchSuggestionsIpc: vi.fn(async () => []),
  getAlbumDetailIpc: vi.fn(),
  getArtistDetailIpc: vi.fn(),
  getRecentSongsIpc: vi.fn(async () => []),
  getListeningStatsIpc: vi.fn(async () => null),
  getPodcastHomeIpc: vi.fn(async () => ({ categories: [], featured: [], personalized: [] })),
  getSubscribedPodcastsIpc: vi.fn(async () => []),
  listAudioOutputDevicesIpc: vi.fn(async () => [{ name: 'PipeWire Built-in', isDefault: true }]),
  selectAudioOutputDeviceIpc: vi.fn(async () => {}),
  setPreferredQualityIpc: vi.fn(async (q) => q),
  switchPlaybackQualityIpc: vi.fn(async () => null),
  getTrackQualitiesIpc: vi.fn(async () => ['standard', 'exhigh', 'lossless']),
  setDesktopLyricsLockedIpc: vi.fn(async (locked) => locked),
  focusMainWindowIpc: vi.fn(async () => {}),
  isTrackLikedIpc: vi.fn(async () => true),
  clearQueueIpc: vi.fn(),
  removeFromQueueIpc: vi.fn(),
  reorderQueueIpc: vi.fn(),
  insertNextInQueueIpc: vi.fn(),
  getTrackLyricsIpc: vi.fn(),
  playTracksIpc: vi.fn(),
  scanLocalFolderIpc: vi.fn(),
  ensureOfficialSourceIpc: vi.fn(),
  commitStagedSourceIpc: vi.fn(),
  toggleSourceEnabledIpc: vi.fn(),
  previewMeisourceFileIpc: vi.fn(),
  chooseMusicPathIpc: vi.fn(),
  logoutSourceAccountIpc: vi.fn(),
  getCommentsIpc: vi.fn(async () => ({ comments: [], hasMore: false, totalCount: 0 })),
  likeCommentIpc: vi.fn(async (_p, _t, _id, _cid, liked) => liked),
  sendCommentIpc: vi.fn(async () => true),
  getPrivateConversationsIpc: vi.fn(async () => []),
  getPrivateMessagesIpc: vi.fn(async () => []),
  sendPrivateTextIpc: vi.fn(async () => true),
  listCloudSongsIpc: vi.fn(async () => ({
    songs: [],
    count: 0,
    usedSize: 0,
    maxSize: 1024 * 1024 * 1024,
    hasMore: false,
    nextOffset: 0,
  })),
  deleteCloudSongIpc: vi.fn(async () => true),
  getSecuritySummaryIpc: vi.fn(async () => ({
    phoneMasked: '138****0000',
    phoneBound: true,
    protectionEnabled: true,
    deviceCount: 1,
    bindings: [{ bindingType: 1, bound: true, displayName: '手机' }],
    errors: [],
  })),
  getAccountDevicesIpc: vi.fn(async () => [
    { key: 'dev-1', name: 'Linux Desktop', region: 'CN', lastActiveTime: 1700000000000, current: true, os: 'Linux' },
  ]),
}));

const track: bridge.TrackDto = {
  providerId: 'local', trackId: 'test/0001', title: '测试音频', artists: [{ name: '测试歌手' }],
  durationMs: 240_000, explicit: false, localPath: '/tmp/test.wav',
};
const playback: bridge.PlaybackEngineStateDto = {
  status: 'paused', queue: [track], currentIndex: 0, positionMs: 1200, energy: 0,
  repeatMode: 'off', shuffleEnabled: false, volume: 0.8,
  equalizer: { enabled: false, gainsDb: Array(10).fill(0) },
};
const boot: bridge.BootstrapPayloadDto = {
  platform: { os: 'linux', session: 'wayland', supportsMpris2: true, colorScheme: 'nopreference' },
  playback, localFolders: ['/tmp'], localTracks: [track], installedSources: [], sessions: [], stateSeq: 1,
};
const lyrics: bridge.LyricsDocumentDto = {
  sourceName: 'test-lrc', isWordByWord: true, offsetMs: 0,
  lines: [{ startMs: 1000, endMs: 2000, text: '歌词测试', translation: '翻译测试', voice: 'main', syllables: [{ startMs: 1000, durationMs: 1000, text: '歌词测试' }] }],
};

beforeEach(() => {
  usePlayerStore.setState(usePlayerStore.getInitialState(), true);
  vi.clearAllMocks();
  vi.mocked(bridge.fetchBootstrapState).mockResolvedValue(boot);
  vi.mocked(bridge.fetchPlaybackState).mockResolvedValue(playback);
  vi.mocked(bridge.getTrackLyricsIpc).mockResolvedValue(lyrics);
  vi.mocked(bridge.playTracksIpc).mockResolvedValue({ ...playback, status: 'playing' });
  vi.mocked(bridge.startQrLoginIpc).mockResolvedValue({
    attemptId: 1,
    packageId: 'org.meilox.source.netease',
    stage: 'waiting_scan',
    qrMatrix: { size: 37, svgPath: 'M0 0h7v1h-7z' },
    message: '请使用网易云音乐 App 扫码登录',
    retryable: false,
  });
});

describe('MeiloX-Linux Desktop Shell (MeloXDesktop V10)', () => {
  it('renders MeloXDesktop sidebar, bottom account row, and floating bottom bar when track is loaded', async () => {
    render(<App />);
    expect(screen.getByRole('navigation', { name: '主导航' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '账户与登录' })).toBeInTheDocument();
    expect(await screen.findAllByText('测试音频')).not.toHaveLength(0);
    expect(screen.getByRole('button', { name: '播放' })).toBeEnabled();
  });

  it('hides the bottom player bar completely when queue is empty', async () => {
    vi.mocked(bridge.fetchBootstrapState).mockResolvedValue({
      ...boot,
      localTracks: [],
      playback: { ...playback, queue: [], currentIndex: null, status: 'stopped' },
    });
    render(<App />);
    await screen.findByRole('button', { name: '登录网易云音乐' });
    expect(screen.queryByRole('button', { name: '播放' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '打开沉浸播放页' })).not.toBeInTheDocument();
  });

  it('toggles 258px right lyrics/queue panel and opens immersive fullscreen player with unified dock & quality switcher', async () => {
    const neteaseTrack: bridge.TrackDto = {
      providerId: 'netease',
      trackId: '186016',
      title: '晴天',
      artists: [{ name: '周杰伦' }],
      album: { title: '叶惠美' },
      durationMs: 269_000,
      explicit: false,
      qualityLabel: 'exhigh',
    };
    vi.mocked(bridge.fetchBootstrapState).mockResolvedValue({
      ...boot,
      playback: { ...playback, queue: [neteaseTrack], currentIndex: 0 },
    });
    render(<App />);
    await waitFor(() => expect(screen.getByRole('button', { name: '切换歌词侧栏' })).toBeEnabled());

    fireEvent.click(screen.getByRole('button', { name: '切换歌词侧栏' }));
    expect(screen.getByRole('complementary', { name: '歌词侧栏' })).toBeInTheDocument();
    expect(await screen.findByText('歌词测试')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '切换播放队列侧栏' }));
    expect(screen.getByRole('complementary', { name: '播放队列侧栏' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '关闭右侧面板' }));
    expect(screen.queryByRole('complementary', { name: '播放队列侧栏' })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '打开沉浸播放页' }));
    expect(screen.getByRole('dialog', { name: '全屏播放器' })).toBeInTheDocument();
    // Auto-synced liked state from isTrackLikedIpc
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '取消喜欢当前歌曲' })).toBeInTheDocument(),
    );
    // Only ONE desktop lyrics button inside fullscreen player (no duplicate)
    expect(screen.getAllByRole('button', { name: '切换桌面悬浮歌词' })).toHaveLength(1);
    // Interactive quality switcher
    fireEvent.click(screen.getByRole('button', { name: '切换播放音质' }));
    fireEvent.click(await screen.findByRole('menuitem', { name: '无损 SQ' }));
    expect(bridge.switchPlaybackQualityIpc).toHaveBeenCalledWith('lossless');

    fireEvent.click(screen.getByRole('button', { name: '切换翻译歌词' }));
    expect(screen.queryByText('翻译测试')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '调整歌词时间偏移' }));
    fireEvent.click(screen.getByRole('button', { name: '歌词延后 100ms' }));
    expect(screen.getAllByText('+100ms')).not.toHaveLength(0);
  });

  it('opens login modal when guest clicks bottom sidebar row and account modal when authenticated', async () => {
    render(<App />);
    await screen.findByRole('button', { name: '登录网易云音乐' });
    fireEvent.click(screen.getByRole('button', { name: '账户与登录' }));
    expect(screen.getByRole('dialog', { name: '登录网易云音乐' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    expect(screen.queryByRole('dialog', { name: '登录网易云音乐' })).not.toBeInTheDocument();
    expect(bridge.cancelQrLoginIpc).toHaveBeenCalled();

    act(() => {
      usePlayerStore.getState().applySessionUpdate({
        packageId: 'org.meilox.source.netease',
        providerId: 'netease',
        status: 'authenticated',
        account: { accountId: '10086', displayName: '测试用户' },
        sessionEpoch: 1,
        sourceRevision: 1,
        vaultMode: 'private_key_file',
      });
    });
    fireEvent.click(screen.getByRole('button', { name: '账户：测试用户' }));
    expect(screen.getByRole('dialog', { name: '账户' })).toBeInTheDocument();
    expect(screen.getByText('退出登录')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '完成' }));
    expect(screen.queryByRole('dialog', { name: '账户' })).not.toBeInTheDocument();

    // Pure NetEase sidebar: no local music or plugin store clutter in nav
    expect(screen.queryByRole('button', { name: '本地音乐' })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    expect(screen.getByText('10 段参量均衡器 (Rust Biquad DSP)')).toBeInTheDocument();
    // Defaults to dark mode; clicking toggles off
    expect(document.documentElement).toHaveClass('dark');
    fireEvent.click(screen.getByRole('checkbox', { name: /深色模式/ }));
    expect(document.documentElement).not.toHaveClass('dark');
    fireEvent.click(screen.getByRole('checkbox', { name: /减弱透明度/ }));
    expect(document.documentElement).toHaveClass('reduce-transparency');
  });

  it('renders crisp QR code in LoginModal, supports refresh & SMS platform limit disclosure, and closes cleanly on auth', async () => {
    let loginHandler: ((snap: bridge.QrLoginSnapshotDto) => void) | undefined;
    vi.mocked(bridge.subscribeLoginState).mockImplementation(async (cb) => {
      loginHandler = cb;
      return () => {};
    });
    const neteaseSource: bridge.InstalledSourceSummaryDto = {
      packageId: 'org.meilox.source.netease',
      providerId: 'netease',
      name: '网易云音乐',
      author: 'MeiloX contributors',
      version: '0.1.23',
      apiVersion: 2,
      enabled: true,
      capabilities: ['feature.invoke'],
      networkGrants: ['music.163.com'],
      sha256: 'abc',
    };
    vi.mocked(bridge.fetchBootstrapState).mockResolvedValue({
      ...boot,
      installedSources: [neteaseSource],
    });

    render(<App />);
    await screen.findByRole('button', { name: '登录网易云音乐' });
    fireEvent.click(screen.getByRole('button', { name: '账户与登录' }));

    expect(await screen.findByRole('img', { name: '网易云音乐扫码登录二维码' })).toBeInTheDocument();
    expect(screen.getByText('请使用网易云音乐 App 扫码登录')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: '短信登录' }));
    expect(screen.getByText('Linux 桌面端暂不支持短信验证码登录')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '返回扫码登录' }));

    fireEvent.click(screen.getByRole('button', { name: '刷新二维码' }));
    expect(bridge.startQrLoginIpc).toHaveBeenCalledTimes(2);

    act(() => {
      loginHandler?.({
        attemptId: 2,
        packageId: 'org.meilox.source.netease',
        stage: 'authenticated',
        message: '已登录：真实用户',
        retryable: false,
        account: { accountId: '42', displayName: '真实用户' },
      });
    });
    await waitFor(() => {
      expect(screen.queryByRole('dialog', { name: '登录网易云音乐' })).not.toBeInTheDocument();
    });
  });

  it('reports playback failures and hides bottom bar when queue is cleared', async () => {
    render(<App />);
    await waitFor(() => expect(usePlayerStore.getState().lyrics.lines).toHaveLength(1));
    vi.mocked(bridge.playTracksIpc).mockRejectedValue('文件无法读取');
    act(() => usePlayerStore.getState().selectTrack(0));
    expect(await screen.findByRole('alert')).toHaveTextContent('文件无法读取');
    act(() => usePlayerStore.getState().applyCorePlayback({ ...playback, queue: [], currentIndex: null, status: 'stopped' }));
    expect(usePlayerStore.getState().lyrics.lines).toHaveLength(0);
    expect(screen.queryByRole('button', { name: '播放' })).not.toBeInTheDocument();
  });

  it('renders the actual floating lyrics and lock control', async () => {
    render(<DesktopLyricsWindow />);
    expect(await screen.findByText('歌词测试')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '锁定悬浮歌词' }));
    expect(screen.getByRole('button', { name: '解锁悬浮歌词' })).toBeInTheDocument();
  });

  it('acquires official NetEase source with permission approval without manual cookie entry', async () => {
    const installedSummary: bridge.InstalledSourceSummaryDto = {
      packageId: 'org.meilox.source.netease',
      providerId: 'netease',
      name: '网易云音乐',
      author: 'MeiloX contributors',
      version: '0.1.23',
      apiVersion: 2,
      enabled: true,
      capabilities: ['catalog.search', 'feature.invoke'],
      networkGrants: ['music.163.com'],
      sha256: '89da08e05161c0f6a9218dee7a8f68e130f689e1027823cad532137a40937c48',
      sourceRevision: 1,
      storagePermission: true,
      effectGrants: ['web.auth'],
      nativeSdkGrants: ['netease.transport'],
      installOrigin: 'official_registry',
      repository: 'https://github.com/MeiloX/MeiloX-Netease-Source',
    };
    vi.mocked(bridge.ensureOfficialSourceIpc).mockResolvedValue({
      status: 'needs_approval',
      packageId: 'org.meilox.source.netease',
      providerId: 'netease',
      preview: {
        packageId: 'org.meilox.source.netease',
        providerId: 'netease',
        name: '网易云音乐',
        author: 'MeiloX contributors',
        version: '0.1.23',
        apiVersion: 2,
        sha256: installedSummary.sha256,
        origin: 'official_registry',
        repository: 'https://github.com/MeiloX/MeiloX-Netease-Source',
        permissions: {
          network: ['music.163.com'],
          storage: true,
          effects: ['web.auth'],
          nativeSdks: ['netease.transport'],
        },
        permissionDiff: {
          addedNetwork: ['music.163.com'],
          removedNetwork: [],
          addedEffects: ['web.auth'],
          removedEffects: [],
          addedNativeSdks: ['netease.transport'],
          removedNativeSdks: [],
          storageChanged: [false, true],
        },
        requiresPermissionApproval: true,
        alreadyInstalledSameHash: false,
      },
      message: '已从官方仓库核验 网易云音乐 v0.1.23，请确认来源、摘要与权限后安装',
      availableActions: ['approve_and_install', 'import_offline_file', 'continue_local'],
      installedSources: [],
    });
    vi.mocked(bridge.commitStagedSourceIpc).mockResolvedValue([installedSummary]);

    render(<App />);
    fireEvent.click(await screen.findByRole('button', { name: '登录网易云音乐' }));

    expect(await screen.findByRole('region', { name: '音源核验与权限确认' })).toBeInTheDocument();
    expect(screen.getByText(/89da08e05161c0f6a9218dee7a8f68e130f689e1027823cad532137a40937c48/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '确认权限并安装' }));

    await waitFor(() => expect(bridge.commitStagedSourceIpc).toHaveBeenCalledWith(
      'org.meilox.source.netease',
      installedSummary.sha256,
    ));
    expect(usePlayerStore.getState().activeSource).toBe('netease');
  });

  it('offers deterministic recovery actions when offline while keeping local music usable', async () => {
    vi.mocked(bridge.ensureOfficialSourceIpc).mockResolvedValueOnce({
      status: 'offline',
      packageId: 'org.meilox.source.netease',
      providerId: 'netease',
      message: '当前无法连接官方音源仓库。请重试、从本地导入或继续使用本地音乐',
      availableActions: ['retry', 'import_offline_file', 'continue_local'],
      installedSources: [],
    });

    render(<App />);
    fireEvent.click(await screen.findByRole('button', { name: '登录网易云音乐' }));
    expect(await screen.findByRole('button', { name: '重试获取' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '从本地导入 .meisource' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '继续使用本地音乐' }));
    expect(screen.getByText('本地音乐目录扫描')).toBeInTheDocument();
  });

  it('browses created/saved playlists, opens playlist detail with pagination & duplicates, and plays clicked row', async () => {
    vi.mocked(bridge.fetchBootstrapState).mockResolvedValue({
      ...boot,
      sessions: [{
        packageId: 'org.meilox.source.netease',
        providerId: 'netease',
        status: 'authenticated',
        account: { accountId: '999', displayName: '乐迷甲' },
        sessionEpoch: 2,
        sourceRevision: 1,
        vaultMode: 'private_key_file',
      }],
    });
    vi.mocked(bridge.listUserPlaylistsIpc).mockImplementation(async ({ kind }) => ({
      items: [{
        providerId: 'netease',
        playlistId: kind === 'created' ? 'pl-created-1' : 'pl-saved-1',
        title: kind === 'created' ? '我的自建歌单' : '我的收藏歌单',
        creatorName: kind === 'created' ? '乐迷甲' : '精选电台',
        trackCount: 35,
        editableActions: [],
        isLikedPlaylist: false,
      }],
      hasMore: false,
      nextOffset: 1,
    }));
    const t1: bridge.TrackDto = {
      providerId: 'netease', trackId: '1001', title: '曲目一',
      artists: [{ name: '歌手A' }], album: { title: '专辑A' }, durationMs: 210_000, explicit: false,
    };
    const t2: bridge.TrackDto = {
      providerId: 'netease', trackId: '1002', title: '曲目二',
      artists: [{ name: '歌手B' }], album: { title: '专辑B' }, durationMs: 185_000, explicit: false,
    };
    vi.mocked(bridge.getPlaylistDetailIpc).mockResolvedValue({
      playlist: {
        providerId: 'netease', playlistId: 'pl-created-1', title: '我的自建歌单',
        creatorName: '乐迷甲', trackCount: 3, playCount: 12000, editableActions: [], isLikedPlaylist: false,
      },
      trackIds: ['1001', '1002', '1001'],
      tracks: [t1, t2],
      unavailableIndices: [],
      supportsCatalogBatch: true,
      catalogBatchSize: 1000,
      hasMorePagedTracks: false,
    });
    vi.mocked(bridge.hydratePlaylistTracksIpc).mockResolvedValue({
      offset: 2,
      tracks: [t1],
      unavailableIndices: [],
      hasMore: false,
      nextOffset: 3,
    });

    render(<App />);
    await screen.findByRole('button', { name: '收藏歌单' });
    fireEvent.click(screen.getByRole('button', { name: '收藏歌单' }));
    expect(await screen.findByText('我的自建歌单')).toBeInTheDocument();
    expect(await screen.findByText('我的收藏歌单')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '打开歌单 我的自建歌单' }));
    expect(await screen.findByText('曲目一')).toBeInTheDocument();
    expect(screen.getByText('曲目二')).toBeInTheDocument();

    // Load second page containing duplicate track t1 at row 3
    fireEvent.click(screen.getByRole('button', { name: /加载更多/ }));
    await waitFor(() => expect(screen.getAllByText('曲目一')).toHaveLength(2));

    // Clicking row 2 plays with exact index 1
    fireEvent.click(screen.getByText('曲目二'));
    expect(bridge.playTracksIpc).toHaveBeenCalledWith([t1, t2, t1], 1);
  });

  it('supports 4-type search, settings audio device & quality selection, and queue clear', async () => {
    vi.mocked(bridge.searchCatalogIpc).mockResolvedValue({
      searchType: 'album',
      tracks: [],
      playlists: [],
      albums: [{
        providerId: 'netease', albumId: 'alb-1', title: '叶惠美',
        artists: [{ name: '周杰伦', artistId: 'art-1' }],
      }],
      artists: [],
      hasMore: false,
      nextOffset: 1,
    });
    vi.mocked(bridge.clearQueueIpc).mockResolvedValue({
      ...playback, queue: [], currentIndex: null, status: 'stopped',
    });

    render(<App />);
    await screen.findByRole('button', { name: '搜索' });

    fireEvent.click(screen.getByRole('button', { name: '搜索' }));
    fireEvent.click(screen.getByRole('tab', { name: '专辑' }));
    fireEvent.change(screen.getByRole('textbox', { name: '搜索音乐' }), { target: { value: '叶惠美' } });
    expect(await screen.findByText('叶惠美')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '设置' }));
    expect(await screen.findByText(/PipeWire Built-in/)).toBeInTheDocument();
    fireEvent.change(screen.getByRole('combobox', { name: '偏好在线音质' }), { target: { value: 'lossless' } });
    expect(bridge.setPreferredQualityIpc).toHaveBeenCalledWith('lossless');

    fireEvent.click(screen.getByRole('button', { name: '切换播放队列侧栏' }));
    fireEvent.click(screen.getByRole('button', { name: '清除' }));
    await waitFor(() => expect(bridge.clearQueueIpc).toHaveBeenCalled());
  });

  it('renders R3 cloud songs with quota, private messages, and read-only security center restrictions', async () => {
    vi.mocked(bridge.fetchBootstrapState).mockResolvedValue({
      ...boot,
      sessions: [{
        packageId: 'org.meilox.source.netease',
        providerId: 'netease',
        status: 'authenticated',
        account: { accountId: '999', displayName: '乐迷甲' },
        sessionEpoch: 2,
        sourceRevision: 1,
        vaultMode: 'private_key_file',
      }],
    });
    vi.mocked(bridge.listCloudSongsIpc).mockResolvedValue({
      songs: [{
        id: 'cloud-1',
        name: '云盘演示曲',
        artist: '独立音乐人',
        album: '云端专辑',
        durationMs: 205_000,
        fileSize: 8 * 1024 * 1024,
        bitrate: 320,
        addTime: 1700000000000,
      }],
      count: 1,
      usedSize: 8 * 1024 * 1024,
      maxSize: 5 * 1024 * 1024 * 1024,
      hasMore: false,
      nextOffset: 1,
    });
    vi.mocked(bridge.getPrivateConversationsIpc).mockResolvedValue([{
      id: 'conv-1',
      peerId: 'u-1',
      peerName: '好友乙',
      lastMessageTime: 1700000000000,
      summary: '分享一首歌',
      unreadCount: 1,
      isOfficialGroup: false,
    }]);
    vi.mocked(bridge.getPrivateMessagesIpc).mockResolvedValue([{
      id: 'm-1',
      fromId: 'u-1',
      fromName: '好友乙',
      time: 1700000000000,
      text: '你好，推荐听听这张专辑',
    }]);

    render(<App />);
    await screen.findByRole('button', { name: '账户：乐迷甲' });

    fireEvent.click(screen.getByRole('button', { name: '账户：乐迷甲' }));
    fireEvent.click(screen.getByRole('button', { name: '音乐云盘' }));
    expect(await screen.findByText('云盘演示曲')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '账户：乐迷甲' }));
    fireEvent.click(screen.getByRole('button', { name: '私信' }));
    expect(await screen.findAllByText('好友乙')).not.toHaveLength(0);
    expect(await screen.findByText('你好，推荐听听这张专辑')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '账户：乐迷甲' }));
    fireEvent.click(screen.getByRole('button', { name: '账户设置' }));
    expect(await screen.findByText('138****0000')).toBeInTheDocument();
    expect(screen.getByText(/Linux Desktop/)).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Linux 平台受限操作与替代入口说明' })).toBeInTheDocument();
  });
});
