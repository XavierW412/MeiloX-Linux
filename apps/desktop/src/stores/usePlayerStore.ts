import { create } from 'zustand';
import {
  cycleRepeatModeIpc,
  type EqualizerStateDto,
  fetchBootstrapState,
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
  subscribePlaybackState,
  togglePlayPauseIpc,
  toggleShuffleIpc,
  type TrackDto,
} from '../api/bridge';

export type NavRoute =
  | 'home'
  | 'discover'
  | 'library'
  | 'songs'
  | 'playlists'
  | 'albums'
  | 'downloads'
  | 'local'
  | 'sources'
  | 'settings';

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

export const DEMO_TRACKS: UiTrack[] = [
  {
    id: 'local:snow-illusion',
    providerId: 'local',
    title: '雪幻ティルナノーグ',
    artist: 'Yonder Voice, 瑶山百霊',
    album: '雪幻ティルナノーグ',
    durationMs: 333_000,
    quality: '无损 FLAC',
    palette: PALETTES[0],
  },
  {
    id: 'local:liquid-horizon',
    providerId: 'local',
    title: 'Liquid Horizon (Acoustic)',
    artist: 'MeiloX Reference Ensemble',
    album: 'Glass & Air',
    durationMs: 248_000,
    quality: 'Hi-Res 24bit/96kHz',
    palette: PALETTES[1],
  },
  {
    id: 'local:aurora-fm',
    providerId: 'local',
    title: 'Midnight Wayland',
    artist: 'PipeWire Sessions',
    album: 'Ubuntu Nightscape',
    durationMs: 215_000,
    quality: 'FLAC 16bit/44.1kHz',
    palette: PALETTES[2],
  },
];

export const DEFAULT_DEMO_LYRICS: LyricsDocumentDto = {
  sourceName: 'demo-amll-ttml',
  isWordByWord: true,
  offsetMs: 0,
  lines: [
    {
      startMs: 12_000,
      endMs: 25_000,
      text: '風 原初のどよめき',
      translation: '风 发出最原始的响声',
      romanization: 'ka ze  ge n sho no do yo me ki',
      voice: 'main',
      syllables: [
        { startMs: 12_000, durationMs: 2_500, text: '風 ' },
        { startMs: 14_500, durationMs: 3_500, text: '原初の' },
        { startMs: 18_000, durationMs: 5_000, text: 'どよめき' },
      ],
    },
    {
      startMs: 26_000,
      endMs: 40_000,
      text: '遥かティルナノーグ',
      translation: '遥远的梦幻岛',
      romanization: 'ha ru ka ti ru na no o gu',
      voice: 'main',
      syllables: [
        { startMs: 26_000, durationMs: 4_000, text: '遥か' },
        { startMs: 30_000, durationMs: 4_500, text: 'ティル' },
        { startMs: 34_500, durationMs: 5_500, text: 'ナノーグ' },
      ],
    },
    {
      startMs: 44_000,
      endMs: 57_000,
      text: '青い雫 瞳に舞う雪',
      translation: '蓝色的水滴 瞳孔中雪花飞舞',
      romanization: 'a o i shi zu ku  hi to mi ni ma u yu ki',
      voice: 'main',
      syllables: [
        { startMs: 44_000, durationMs: 3_500, text: '青い雫 ' },
        { startMs: 47_500, durationMs: 4_000, text: '瞳に' },
        { startMs: 51_500, durationMs: 4_500, text: '舞う雪' },
      ],
    },
    {
      startMs: 58_000,
      endMs: 72_000,
      text: '悴む両手で拭えるはずもない',
      translation: '无法用冻僵的双手擦拭',
      romanization: 'ka ji ka mu ryo u te de nu gu e ru ha zu mo na i',
      voice: 'main',
      syllables: [],
    },
    {
      startMs: 74_000,
      endMs: 88_000,
      text: '約束の春は まだ遠いまほろば',
      translation: '约定的春天还在遥远的仙境中',
      romanization: 'ya ku so ku no ha ru ha  ma da to o i ma ho ro ba',
      voice: 'main',
      syllables: [],
    },
  ],
};

interface PlayerStore {
  route: NavRoute;
  sidebarCollapsed: boolean;
  darkMode: boolean;
  reduceTransparency: boolean;
  fullscreenOpen: boolean;
  activeSource: string;
  searchQuery: string;
  platformSummary: string;
  localFolders: string[];
  localTracks: UiTrack[];
  installedSources: InstalledSourceSummaryDto[];
  tracks: UiTrack[];
  currentIndex: number;
  isPlaying: boolean;
  positionMs: number;
  energy: number;
  volume: number;
  shuffle: boolean;
  repeatMode: 'off' | 'all' | 'one';
  equalizer: EqualizerStateDto;
  lyrics: LyricsDocumentDto;
  scanningLocal: boolean;
  hydrateFromCore: () => Promise<() => void>;
  applyCorePlayback: (state: PlaybackEngineStateDto) => void;
  scanLocalFolder: (folder: string) => Promise<void>;
  setRoute: (route: NavRoute) => void;
  toggleSidebar: () => void;
  toggleDarkMode: () => void;
  toggleReduceTransparency: () => void;
  setFullscreenOpen: (open: boolean) => void;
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
  setLyrics: (doc: LyricsDocumentDto) => void;
}

export const usePlayerStore = create<PlayerStore>((set, get) => ({
  route: 'home',
  sidebarCollapsed: false,
  darkMode: false,
  reduceTransparency: false,
  fullscreenOpen: false,
  activeSource: 'local',
  searchQuery: '',
  platformSummary: 'Linux · MPRIS2 Ready',
  localFolders: [],
  localTracks: [],
  installedSources: [],
  tracks: DEMO_TRACKS,
  currentIndex: 0,
  isPlaying: false,
  positionMs: 38_000,
  energy: 0,
  volume: 0.85,
  shuffle: false,
  repeatMode: 'all',
  equalizer: { enabled: false, gainsDb: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
  lyrics: DEFAULT_DEMO_LYRICS,
  scanningLocal: false,

  hydrateFromCore: async () => {
    const boot = await fetchBootstrapState();
    if (boot) {
      const localTracks = boot.localTracks.map(dtoToUiTrack);
      set({
        platformSummary: `${boot.platform.os} (${boot.platform.session})${
          boot.platform.supportsMpris2 ? ' · MPRIS2' : ''
        }`,
        localFolders: boot.localFolders,
        localTracks,
        installedSources: boot.installedSources,
      });
      if (boot.playback.queue.length > 0) {
        get().applyCorePlayback(boot.playback);
      } else if (localTracks.length > 0) {
        set({ tracks: localTracks, currentIndex: 0 });
      }
    }
    return subscribePlaybackState((state) => {
      get().applyCorePlayback(state);
    });
  },

  applyCorePlayback: (state) => {
    const prevId = get().tracks[get().currentIndex]?.id;
    const queue = state.queue.length > 0 ? state.queue.map(dtoToUiTrack) : get().tracks;
    const idx = state.currentIndex ?? 0;
    set({
      tracks: queue,
      currentIndex: idx,
      isPlaying: state.status === 'playing',
      positionMs: state.positionMs,
      energy: state.energy,
      volume: state.volume,
      shuffle: state.shuffleEnabled,
      repeatMode: state.repeatMode,
      equalizer: state.equalizer,
    });
    const nextTrack = queue[idx];
    if (nextTrack?.raw && nextTrack.id !== prevId) {
      void getTrackLyricsIpc(nextTrack.raw).then((doc) => {
        if (doc && doc.lines.length > 0) {
          set({ lyrics: doc });
        }
      });
    }
  },

  scanLocalFolder: async (folder) => {
    if (!folder.trim()) return;
    set({ scanningLocal: true });
    try {
      const dtos = await scanLocalFolderIpc(folder.trim());
      const uiTracks = dtos.map(dtoToUiTrack);
      set((s) => ({
        localFolders: s.localFolders.includes(folder.trim())
          ? s.localFolders
          : [...s.localFolders, folder.trim()],
        localTracks: uiTracks,
        scanningLocal: false,
      }));
    } catch {
      set({ scanningLocal: false });
    }
  },

  setRoute: (route) => set({ route }),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
  toggleDarkMode: () => set((s) => ({ darkMode: !s.darkMode })),
  toggleReduceTransparency: () => set((s) => ({ reduceTransparency: !s.reduceTransparency })),
  setFullscreenOpen: (open) => set({ fullscreenOpen: open }),
  setActiveSource: (activeSource) => set({ activeSource }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),

  playTrackList: (list, index) => {
    set({ tracks: list, currentIndex: index, positionMs: 0, isPlaying: true });
    const rawList = list.map((t) => t.raw).filter((t): t is TrackDto => Boolean(t));
    if (rawList.length === list.length && rawList.length > 0) {
      void playTracksIpc(rawList, index).then((st) => {
        if (st) get().applyCorePlayback(st);
      });
    }
  },

  selectTrack: (index) => {
    const list = get().tracks;
    get().playTrackList(list, index);
  },

  togglePlayPause: () => {
    set((s) => ({ isPlaying: !s.isPlaying }));
    void togglePlayPauseIpc().then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  nextTrack: () => {
    set((s) => ({
      currentIndex: (s.currentIndex + 1) % s.tracks.length,
      positionMs: 0,
      isPlaying: true,
    }));
    void nextTrackIpc().then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  prevTrack: () => {
    set((s) => ({
      currentIndex: (s.currentIndex - 1 + s.tracks.length) % s.tracks.length,
      positionMs: 0,
      isPlaying: true,
    }));
    void previousTrackIpc().then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  seek: (positionMs) => {
    set({ positionMs });
    void seekTrackIpc(positionMs).then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  setVolume: (volume) => {
    const clamped = Math.max(0, Math.min(1, volume));
    set({ volume: clamped });
    void setVolumeIpc(clamped).then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  toggleShuffle: () => {
    set((s) => ({ shuffle: !s.shuffle }));
    void toggleShuffleIpc().then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  cycleRepeat: () => {
    set((s) => ({
      repeatMode: s.repeatMode === 'off' ? 'all' : s.repeatMode === 'all' ? 'one' : 'off',
    }));
    void cycleRepeatModeIpc().then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  setEqualizer: (equalizer) => {
    set({ equalizer });
    void setEqualizerIpc(equalizer).then((st) => {
      if (st) get().applyCorePlayback(st);
    });
  },

  setInstalledSources: (installedSources) => set({ installedSources }),
  setLyrics: (lyrics) => set({ lyrics }),
}));
