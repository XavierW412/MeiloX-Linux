import { create } from 'zustand';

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

export interface DemoTrack {
  id: string;
  providerId: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  quality: string;
  palette: [string, string, string, string];
}

export interface DemoLyricLine {
  startMs: number;
  text: string;
  translation: string;
  romanization?: string;
}

export const DEMO_TRACKS: DemoTrack[] = [
  {
    id: 'local:snow-illusion',
    providerId: 'local',
    title: '雪幻ティルナノーグ',
    artist: 'Yonder Voice, 瑶山百霊',
    album: '雪幻ティルナノーグ',
    durationMs: 333_000,
    quality: '无损 FLAC',
    palette: ['#4d5b7c', '#987c54', '#394661', '#6e5c45'],
  },
  {
    id: 'local:liquid-horizon',
    providerId: 'local',
    title: 'Liquid Horizon (Acoustic)',
    artist: 'MeiloX Reference Ensemble',
    album: 'Glass & Air',
    durationMs: 248_000,
    quality: 'Hi-Res 24bit/96kHz',
    palette: ['#2c5b6e', '#7c4b68', '#1b2b42', '#4c324a'],
  },
  {
    id: 'local:aurora-fm',
    providerId: 'local',
    title: 'Midnight Wayland',
    artist: 'PipeWire Sessions',
    album: 'Ubuntu Nightscape',
    durationMs: 215_000,
    quality: 'FLAC 16bit/44.1kHz',
    palette: ['#3d346b', '#874454', '#1e2038', '#4d2b3b'],
  },
];

export const DEMO_LYRICS: DemoLyricLine[] = [
  {
    startMs: 12_000,
    text: '風 原初のどよめき',
    translation: '风 发出最原始的响声',
    romanization: 'ka ze  ge n sho no do yo me ki',
  },
  {
    startMs: 26_000,
    text: '遥かティルナノーグ',
    translation: '遥远的梦幻岛',
    romanization: 'ha ru ka ti ru na no o gu',
  },
  {
    startMs: 44_000,
    text: '青い雫 瞳に舞う雪',
    translation: '蓝色的水滴 瞳孔中雪花飞舞',
    romanization: 'a o i shi zu ku  hi to mi ni ma u yu ki',
  },
  {
    startMs: 58_000,
    text: '悴む両手で拭えるはずもない',
    translation: '无法用冻僵的双手擦拭',
    romanization: 'ka ji ka mu ryo u te de nu gu e ru ha zu mo na i',
  },
  {
    startMs: 74_000,
    text: '約束の春は まだ遠いまほろば',
    translation: '约定的春天还在遥远的仙境中',
    romanization: 'ya ku so ku no ha ru ha  ma da to o i ma ho ro ba',
  },
];

interface PlayerStore {
  route: NavRoute;
  sidebarCollapsed: boolean;
  darkMode: boolean;
  reduceTransparency: boolean;
  fullscreenOpen: boolean;
  activeSource: string;
  searchQuery: string;
  tracks: DemoTrack[];
  currentIndex: number;
  isPlaying: boolean;
  positionMs: number;
  shuffle: boolean;
  repeatMode: 'off' | 'all' | 'one';
  setRoute: (route: NavRoute) => void;
  toggleSidebar: () => void;
  toggleDarkMode: () => void;
  toggleReduceTransparency: () => void;
  setFullscreenOpen: (open: boolean) => void;
  setActiveSource: (source: string) => void;
  setSearchQuery: (q: string) => void;
  selectTrack: (index: number) => void;
  togglePlayPause: () => void;
  nextTrack: () => void;
  prevTrack: () => void;
  seek: (ms: number) => void;
  toggleShuffle: () => void;
  cycleRepeat: () => void;
}

export const usePlayerStore = create<PlayerStore>((set) => ({
  route: 'home',
  sidebarCollapsed: false,
  darkMode: false,
  reduceTransparency: false,
  fullscreenOpen: false,
  activeSource: 'local',
  searchQuery: '',
  tracks: DEMO_TRACKS,
  currentIndex: 0,
  isPlaying: false,
  positionMs: 38_000,
  shuffle: false,
  repeatMode: 'all',
  setRoute: (route) => set({ route }),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
  toggleDarkMode: () => set((s) => ({ darkMode: !s.darkMode })),
  toggleReduceTransparency: () => set((s) => ({ reduceTransparency: !s.reduceTransparency })),
  setFullscreenOpen: (open) => set({ fullscreenOpen: open }),
  setActiveSource: (activeSource) => set({ activeSource }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  selectTrack: (index) => set({ currentIndex: index, positionMs: 0, isPlaying: true }),
  togglePlayPause: () => set((s) => ({ isPlaying: !s.isPlaying })),
  nextTrack: () =>
    set((s) => ({
      currentIndex: (s.currentIndex + 1) % s.tracks.length,
      positionMs: 0,
      isPlaying: true,
    })),
  prevTrack: () =>
    set((s) => ({
      currentIndex: (s.currentIndex - 1 + s.tracks.length) % s.tracks.length,
      positionMs: 0,
      isPlaying: true,
    })),
  seek: (positionMs) => set({ positionMs }),
  toggleShuffle: () => set((s) => ({ shuffle: !s.shuffle })),
  cycleRepeat: () =>
    set((s) => ({
      repeatMode: s.repeatMode === 'off' ? 'all' : s.repeatMode === 'all' ? 'one' : 'off',
    })),
}));
