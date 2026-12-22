import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface ArtistCredit {
  name: string;
  artistId?: string;
}

export interface AlbumCredit {
  title: string;
  albumId?: string;
}

export interface TrackDto {
  providerId: string;
  trackId: string;
  title: string;
  artists: ArtistCredit[];
  album?: AlbumCredit;
  durationMs: number;
  artworkUri?: string;
  qualityLabel?: string;
  explicit: boolean;
  localPath?: string;
}

export interface EqualizerStateDto {
  enabled: boolean;
  gainsDb: number[];
}

export interface PlaybackEngineStateDto {
  status: 'stopped' | 'loading' | 'playing' | 'paused';
  queue: TrackDto[];
  currentIndex: number | null;
  positionMs: number;
  energy: number;
  repeatMode: 'off' | 'all' | 'one';
  shuffleEnabled: boolean;
  volume: number;
  equalizer: EqualizerStateDto;
}

export interface InstalledSourceSummaryDto {
  packageId: string;
  providerId: string;
  name: string;
  author: string;
  version: string;
  apiVersion: number;
  enabled: boolean;
  capabilities: string[];
  networkGrants: string[];
  sha256: string;
}

export interface LyricSyllableDto {
  startMs: number;
  durationMs: number;
  text: string;
}

export interface LyricLineDto {
  startMs: number;
  endMs: number;
  text: string;
  syllables: LyricSyllableDto[];
  translation?: string;
  romanization?: string;
  voice: 'main' | 'duetSecondary' | 'background';
}

export interface LyricsDocumentDto {
  sourceName: string;
  isWordByWord: boolean;
  offsetMs: number;
  lines: LyricLineDto[];
}

export interface BootstrapPayloadDto {
  platform: {
    os: string;
    desktopEnv?: string;
    session: string;
    supportsMpris2: boolean;
    colorScheme: string;
  };
  playback: PlaybackEngineStateDto;
  localFolders: string[];
  localTracks: TrackDto[];
  installedSources: InstalledSourceSummaryDto[];
}

export interface RegistrySourceEntryDto {
  packageId: string;
  providerId: string;
  name: string;
  repository: string;
  packagePath: string;
  apiVersion: number;
}

export interface RegistryIndexDto {
  schemaVersion: number;
  sources: RegistrySourceEntryDto[];
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function fetchBootstrapState(): Promise<BootstrapPayloadDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<BootstrapPayloadDto>('get_bootstrap_state');
}

export async function scanLocalFolderIpc(folder: string): Promise<TrackDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<TrackDto[]>('scan_local_music', { folder });
}

export async function playTracksIpc(
  tracks: TrackDto[],
  startIndex: number,
): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('play_tracks', { tracks, startIndex });
}

export async function togglePlayPauseIpc(): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('toggle_play_pause');
}

export async function nextTrackIpc(): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('next_track');
}

export async function previousTrackIpc(): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('previous_track');
}

export async function seekTrackIpc(positionMs: number): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('seek_track', { positionMs });
}

export async function setVolumeIpc(volume: number): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('set_volume', { volume });
}

export async function toggleShuffleIpc(): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('toggle_shuffle');
}

export async function cycleRepeatModeIpc(): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('cycle_repeat_mode');
}

export async function setEqualizerIpc(
  eq: EqualizerStateDto,
): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('set_equalizer', { eq });
}

export async function getTrackLyricsIpc(track: TrackDto): Promise<LyricsDocumentDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<LyricsDocumentDto | null>('get_track_lyrics', { track });
}

export async function subscribePlaybackState(
  handler: (state: PlaybackEngineStateDto) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<PlaybackEngineStateDto>('playback-state-changed', (event) => {
    handler(event.payload);
  });
}

export async function fetchRegistryIndexIpc(): Promise<RegistryIndexDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<RegistryIndexDto>('fetch_registry_index');
}

export async function installRegistrySourceIpc(
  entry: RegistrySourceEntryDto,
): Promise<InstalledSourceSummaryDto[] | null> {
  if (!isTauriRuntime()) return null;
  return invoke<InstalledSourceSummaryDto[]>('install_registry_source', { entry });
}

export async function installMeisourceFileIpc(
  path: string,
): Promise<InstalledSourceSummaryDto[] | null> {
  if (!isTauriRuntime()) return null;
  return invoke<InstalledSourceSummaryDto[]>('install_meisource_file', { path });
}

export async function toggleSourceEnabledIpc(
  packageId: string,
  enabled: boolean,
): Promise<InstalledSourceSummaryDto[] | null> {
  if (!isTauriRuntime()) return null;
  return invoke<InstalledSourceSummaryDto[]>('toggle_source_enabled', { packageId, enabled });
}

export async function removeSourceIpc(
  packageId: string,
): Promise<InstalledSourceSummaryDto[] | null> {
  if (!isTauriRuntime()) return null;
  return invoke<InstalledSourceSummaryDto[]>('remove_source', { packageId });
}

export async function searchSourceIpc(
  providerId: string,
  query: string,
): Promise<TrackDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<TrackDto[]>('search_source', { providerId, query });
}

export async function openPluginWebAuthIpc(
  packageId: string,
  url: string,
  title: string,
): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke('open_plugin_web_auth', { packageId, url, title });
}

export async function toggleDesktopLyricsIpc(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('toggle_desktop_lyrics');
}
