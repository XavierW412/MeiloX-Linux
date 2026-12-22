import { create } from 'zustand';
import {
  cycleRepeatModeIpc,
  type EqualizerStateDto,
  fetchBootstrapState,
  fetchPlaybackState,
  getTrackLyricsIpc,
  type InstalledSourceSummaryDto,
  type LyricsDocumentDto,
  nextTrackIpc,
  type PlaybackEngineStateDto,
  playTracksIpc,
  previousTrackIpc,
  scanLocalFolderIpc,
  seekTrackIpc,
  setEqualizerIpc,
  setVolumeIpc,
  type SourceSessionStateDto,
  subscribePlaybackState,
  subscribeSessionState,
  togglePlayPauseIpc,
  toggleShuffleIpc,
  type TrackDto,
} from '../api/bridge';

export type NavRoute =
  | 'search'
  | 'home'
  | 'discover'
  | 'radio'
  | 'liked'
  | 'playlists'
  | 'albums'
  | 'artists'
  | 'podcasts'
  | 'local'
  | 'downloads'
  | 'cloud'
  | 'recent'
  | 'sources'
  | 'settings';

export type RightSidePanel = 'none' | 'lyrics' | 'queue';

export interface DetailStackEntry {
  kind: 'playlist' | 'album' | 'artist';
  providerId: string;
  contentId: string;
  title: string;
  artworkUri?: string;
}

export interface UiTrack {
  id: string;
  providerId: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  quality: string;
  artworkUri?: string;
  localPath?: string;
  palette: [string, string, string, string];
  raw?: TrackDto;
}

const PALETTES: Array<[string, string, string, string]> = [
  ['#4d5b7c', '#987c54', '#394661', '#6e5c45'],
  ['#2c5b6e', '#7c4b68', '#1b2b42', '#4c324a'],
  ['#3d346b', '#874454', '#1e2038', '#4d2b3b'],
  ['#28594c', '#7a6338', '#1a362e', '#4f4024'],
];

export function paletteForKey(key: string): [string, string, string, string] {
  let hash = 0;
  for (let i = 0; i < key.length; i++) {
    hash = (hash * 31 + key.charCodeAt(i)) | 0;
  }
  return PALETTES[Math.abs(hash) % PALETTES.length];
}

export function dtoToUiTrack(dto: TrackDto): UiTrack {
  return {
    id: `${dto.providerId}:${dto.trackId}`,
    providerId: dto.providerId,
    title: dto.title,
    artist: dto.artists.map((a) => a.name).join(', ') || 'Unknown Artist',
    album: dto.album?.title ?? 'Single',
    durationMs: dto.durationMs,
    quality: dto.qualityLabel ?? 'AUDIO',
    artworkUri: dto.artworkUri,
    localPath: dto.localPath,
    palette: paletteForKey(`${dto.title}:${dto.trackId}`),
    raw: dto,
  };
}

export const EMPTY_LYRICS: LyricsDocumentDto = {
  sourceName: '', isWordByWord: false, offsetMs: 0, lines: [],
};

interface PlayerStore {
  route: NavRoute;
  detailStack: DetailStackEntry[];
  returnRouteAfterLogin: NavRoute | null;
  accountModalOpen: boolean;
  loginModalOpen: boolean;
  sidePanel: RightSidePanel;
  sidebarCollapsed: boolean;
  darkMode: boolean;
  reduceTransparency: boolean;
  fullscreenOpen: boolean;
  fullscreenPanel: 'lyrics' | 'queue';
  activeSource: string;
  searchQuery: string;
  platformSummary: string;
  localFolders: string[];
  localTracks: UiTrack[];
  installedSources: InstalledSourceSummaryDto[];
  sessions: SourceSessionStateDto[];
  stateSeq: number;
  tracks: UiTrack[];
  currentIndex: number;
  isPlaying: boolean;
  isLoading: boolean;
  positionMs: number;
  energy: number;
  volume: number;
  shuffle: boolean;
  repeatMode: 'off' | 'all' | 'one';
  equalizer: EqualizerStateDto;
  lyrics: LyricsDocumentDto;
  scanningLocal: boolean;
  booting: boolean;
  error: string | null;
  busyPlayback: boolean;
  clearError: () => void;
  reportError: (error: unknown) => void;
  hydrateFromCore: () => Promise<() => void>;
  applyCorePlayback: (state: PlaybackEngineStateDto) => void;
  scanLocalFolder: (folder: string) => Promise<void>;
  setRoute: (route: NavRoute) => void;
  pushDetail: (entry: DetailStackEntry) => void;
  popDetail: () => void;
  clearDetails: () => void;
  setAccountModalOpen: (open: boolean) => void;
  openLoginModal: (returnRoute?: NavRoute) => void;
  closeLoginModal: () => void;
  toggleSidePanel: (panel: 'lyrics' | 'queue') => void;
  closeSidePanel: () => void;
  toggleSidebar: () => void;
  toggleDarkMode: () => void;
  toggleReduceTransparency: () => void;
  setFullscreenOpen: (open: boolean, panel?: 'lyrics' | 'queue') => void;
  setActiveSource: (source: string) => void;
  setSearchQuery: (q: string) => void;
  playTrackList: (list: UiTrack[], index: number) => void;
  selectTrack: (index: number) => void;
  togglePlayPause: () => void;
  nextTrack: () => void;
  prevTrack: () => void;
  seek: (ms: number) => void;
  setVolume: (vol: number) => void;
  toggleShuffle: () => void;
  cycleRepeat: () => void;
  setEqualizer: (eq: EqualizerStateDto) => void;
  setInstalledSources: (sources: InstalledSourceSummaryDto[]) => void;
  applySessionUpdate: (session: SourceSessionStateDto) => void;
  setLyrics: (doc: LyricsDocumentDto) => void;
}

function preference(key: string, fallback: boolean): boolean {
  try {
    const value = localStorage.getItem(`meilox.${key}`);
    return value === null ? fallback : value === 'true';
  } catch { return fallback; }
}

function savePreference(key: string, value: boolean) {
  try { localStorage.setItem(`meilox.${key}`, String(value)); } catch { /* 当前会话仍可使用 */ }
}

export const usePlayerStore = create<PlayerStore>((set, get) => {
  let lyricsRequest = 0;
  // 播放控制只提交用户意图，最终状态由 Rust 返回或事件同步。
  const runPlayback = async (action: () => Promise<PlaybackEngineStateDto | null>) => {
    set({ busyPlayback: true, error: null });
    try {
      const state = await action();
      if (state) get().applyCorePlayback(state);
    } catch (error) {
      try {
        const state = await fetchPlaybackState();
        if (state) get().applyCorePlayback(state);
      } catch { /* 保留原操作错误 */ }
      get().reportError(error);
    } finally {
      set({ busyPlayback: false });
    }
  };

  return {
    route: 'home',
    detailStack: [],
    returnRouteAfterLogin: null,
    accountModalOpen: false,
    loginModalOpen: false,
    sidePanel: 'none',
    sidebarCollapsed: false,
    darkMode: preference('dark', typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-color-scheme: dark)').matches),
    reduceTransparency: preference('reduce-transparency', false),
    fullscreenOpen: false,
    fullscreenPanel: 'lyrics',
    activeSource: 'local',
    searchQuery: '',
    platformSummary: 'Linux',
    localFolders: [],
    localTracks: [],
    installedSources: [],
    sessions: [],
    stateSeq: 0,
    tracks: [],
    currentIndex: -1,
    isPlaying: false,
    isLoading: false,
    positionMs: 0,
    energy: 0,
    volume: 0.85,
    shuffle: false,
    repeatMode: 'off',
    equalizer: { enabled: false, gainsDb: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
    lyrics: EMPTY_LYRICS,
    scanningLocal: false,
    booting: true,
    error: null,
    busyPlayback: false,
    clearError: () => set({ error: null }),
    reportError: (error) => set({ error: error instanceof Error ? error.message : String(error) }),

    hydrateFromCore: async () => {
      try {
        // 先注册事件监听再取引导快照，避免初始化窗口期丢失会话或播放事件。
        const unlistenPlayback = await subscribePlaybackState((state) => get().applyCorePlayback(state));
        const unlistenSession = await subscribeSessionState((session) => get().applySessionUpdate(session));
        const boot = await fetchBootstrapState();
        if (boot) {
          set((prev) => ({
            platformSummary: `${boot.platform.os} (${boot.platform.session})`,
            localFolders: boot.localFolders,
            localTracks: boot.localTracks.map(dtoToUiTrack),
            installedSources: boot.installedSources,
            sessions: boot.sessions ?? prev.sessions,
            stateSeq: Math.max(prev.stateSeq, boot.stateSeq ?? 0),
          }));
          get().applyCorePlayback(boot.playback);
        }
        return () => {
          unlistenPlayback();
          unlistenSession();
        };
      } catch (error) {
        get().reportError(error);
        return () => {};
      } finally {
        set({ booting: false });
      }
    },

    applyCorePlayback: (state) => {
      const previous = get();
      const prevId = previous.tracks[previous.currentIndex]?.id;
      // 保留相同队列的对象引用，避免进度事件重建列表和动态背景。
      const sameQueue = previous.tracks.length === state.queue.length &&
        previous.tracks.every((track, index) => track.raw?.providerId === state.queue[index].providerId &&
          track.raw?.trackId === state.queue[index].trackId);
      const queue = sameQueue ? previous.tracks : state.queue.map(dtoToUiTrack);
      const idx = state.currentIndex ?? -1;
      const nextTrack = queue[idx];
      set({
        tracks: queue,
        currentIndex: idx,
        isPlaying: state.status === 'playing',
        isLoading: state.status === 'loading',
        positionMs: state.positionMs,
        energy: state.energy,
        volume: state.volume,
        shuffle: state.shuffleEnabled,
        repeatMode: state.repeatMode,
        equalizer: state.equalizer,
        ...(state.error && state.error !== previous.error ? { error: state.error } : {}),
      });
      if (nextTrack?.id !== prevId) {
        const request = ++lyricsRequest;
        set({ lyrics: EMPTY_LYRICS });
        if (nextTrack?.raw) {
          void getTrackLyricsIpc(nextTrack.raw).then((doc) => {
            if (request === lyricsRequest && doc) set({ lyrics: doc });
          }).catch(() => { /* 歌词不可用时保留空状态 */ });
        }
      }
    },

    scanLocalFolder: async (folder) => {
      if (!folder.trim()) return;
      set({ scanningLocal: true, error: null });
      try {
        const dtos = await scanLocalFolderIpc(folder.trim());
        const boot = await fetchBootstrapState();
        set({ localTracks: dtos.map(dtoToUiTrack), localFolders: boot?.localFolders ?? get().localFolders });
      } catch (error) {
        get().reportError(error);
      } finally {
        set({ scanningLocal: false });
      }
    },

    setRoute: (route) => set({ route, detailStack: [], ...(route === 'search' ? {} : { searchQuery: '' }) }),
    pushDetail: (entry) => set((s) => ({ detailStack: [...s.detailStack, entry] })),
    popDetail: () => set((s) => ({ detailStack: s.detailStack.slice(0, -1) })),
    clearDetails: () => set({ detailStack: [] }),
    setAccountModalOpen: (accountModalOpen) => set({ accountModalOpen }),
    openLoginModal: (returnRoute) => set((s) => ({
      loginModalOpen: true,
      accountModalOpen: false,
      returnRouteAfterLogin: returnRoute ?? s.route,
    })),
    closeLoginModal: () => set({ loginModalOpen: false }),
    toggleSidePanel: (panel) => set((s) => ({ sidePanel: s.sidePanel === panel ? 'none' : panel })),
    closeSidePanel: () => set({ sidePanel: 'none' }),
    toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
    toggleDarkMode: () => { const darkMode = !get().darkMode; savePreference('dark', darkMode); set({ darkMode }); },
    toggleReduceTransparency: () => { const reduceTransparency = !get().reduceTransparency; savePreference('reduce-transparency', reduceTransparency); set({ reduceTransparency }); },
    setFullscreenOpen: (open, panel = 'lyrics') => set({ fullscreenOpen: open, fullscreenPanel: panel }),
    setActiveSource: (activeSource) => set({ activeSource }),
    setSearchQuery: (searchQuery) => set({ searchQuery }),
    playTrackList: (list, index) => {
      const rawList = list.map((track) => track.raw).filter((track): track is TrackDto => !!track);
      if (rawList.length !== list.length || !rawList[index]) return;
      void runPlayback(() => playTracksIpc(rawList, index));
    },
    selectTrack: (index) => get().playTrackList(get().tracks, index),
    togglePlayPause: () => { void runPlayback(togglePlayPauseIpc); },
    nextTrack: () => { void runPlayback(nextTrackIpc); },
    prevTrack: () => { void runPlayback(previousTrackIpc); },
    seek: (positionMs) => { void runPlayback(() => seekTrackIpc(positionMs)); },
    setVolume: (volume) => { void runPlayback(() => setVolumeIpc(Math.max(0, Math.min(1, volume)))); },
    toggleShuffle: () => { void runPlayback(toggleShuffleIpc); },
    cycleRepeat: () => { void runPlayback(cycleRepeatModeIpc); },
    setEqualizer: (eq) => { void runPlayback(() => setEqualizerIpc(eq)); },
    setInstalledSources: (installedSources) => set((s) => ({
      installedSources,
      activeSource: installedSources.some((source) => source.enabled && source.providerId === s.activeSource)
        ? s.activeSource : 'local',
    })),
    applySessionUpdate: (session) => set((s) => {
      const existing = s.sessions.find((item) => item.packageId === session.packageId);
      if (existing && session.sessionEpoch < existing.sessionEpoch) {
        return s;
      }
      const next = existing
        ? s.sessions.map((item) => (item.packageId === session.packageId ? session : item))
        : [...s.sessions, session];
      const accountChanged =
        existing?.account?.accountId !== session.account?.accountId ||
        session.status === 'logged_out' ||
        session.status === 'expired';
      return {
        sessions: next,
        ...(accountChanged
          ? { detailStack: s.detailStack.filter((d) => d.providerId !== session.providerId) }
          : {}),
      };
    }),
    setLyrics: (doc) => set({ lyrics: doc }),
  };
});
