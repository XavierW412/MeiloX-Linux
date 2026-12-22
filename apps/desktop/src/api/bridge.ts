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
  error?: string | null;
}

export type SourceInstallOrigin = 'official_registry' | 'local_file' | 'unknown';

export interface SourcePermissionsSnapshotDto {
  network: string[];
  storage: boolean;
  effects: string[];
  nativeSdks: string[];
}

export interface SourcePermissionDiffDto {
  addedNetwork: string[];
  removedNetwork: string[];
  addedEffects: string[];
  removedEffects: string[];
  addedNativeSdks: string[];
  removedNativeSdks: string[];
  storageChanged?: [boolean, boolean] | null;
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
  sourceRevision?: number;
  storagePermission?: boolean;
  effectGrants?: string[];
  nativeSdkGrants?: string[];
  installOrigin?: SourceInstallOrigin;
  repository?: string;
}

export interface SourceInstallPreviewDto {
  packageId: string;
  providerId: string;
  name: string;
  author: string;
  version: string;
  apiVersion: number;
  sha256: string;
  origin: SourceInstallOrigin;
  repository?: string;
  permissions: SourcePermissionsSnapshotDto;
  existingVersion?: string;
  existingSha256?: string;
  permissionDiff: SourcePermissionDiffDto;
  requiresPermissionApproval: boolean;
  alreadyInstalledSameHash: boolean;
}

export type EnsureSourceStatus =
  | 'ready'
  | 'disabled'
  | 'needs_approval'
  | 'offline'
  | 'corrupt_package'
  | 'failed';

export type EnsureSourceAction =
  | 'enable'
  | 'approve_and_install'
  | 'retry'
  | 'import_offline_file'
  | 'continue_local';

export interface EnsureSourceOutcomeDto {
  status: EnsureSourceStatus;
  packageId: string;
  providerId: string;
  installed?: InstalledSourceSummaryDto | null;
  preview?: SourceInstallPreviewDto | null;
  message: string;
  availableActions: EnsureSourceAction[];
  installedSources: InstalledSourceSummaryDto[];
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

export type VaultKeyMode = 'secret_service' | 'private_key_file' | 'ephemeral_session_only';

export type SessionStatus = 'logged_out' | 'authenticated' | 'offline_pending' | 'expired';

export interface AccountSummaryDto {
  accountId: string;
  displayName: string;
  avatarUrl?: string | null;
  sessionType?: string | null;
}

export interface SourceSessionStateDto {
  packageId: string;
  providerId: string;
  status: SessionStatus;
  account?: AccountSummaryDto | null;
  sessionEpoch: number;
  sourceRevision: number;
  verifiedAtUnix?: number | null;
  vaultMode: VaultKeyMode;
  errorMessage?: string | null;
}

export interface QrMatrixDto {
  size: number;
  svgPath: string;
}

export type QrLoginStage =
  | 'idle'
  | 'fetching_key'
  | 'waiting_scan'
  | 'waiting_confirm'
  | 'verifying'
  | 'authenticated'
  | 'expired'
  | 'cancelled'
  | 'error';

export interface QrLoginSnapshotDto {
  attemptId: number;
  packageId: string;
  stage: QrLoginStage;
  qrMatrix?: QrMatrixDto | null;
  expiresAtMs?: number | null;
  message: string;
  retryable: boolean;
  account?: AccountSummaryDto | null;
}

export interface PlaylistSummaryDto {
  providerId: string;
  playlistId: string;
  title: string;
  artworkUri?: string | null;
  creatorName?: string | null;
  trackCount?: number | null;
  description?: string | null;
  playCount?: number | null;
  editableActions: string[];
  isLikedPlaylist: boolean;
}

export interface PlaylistPageDto {
  items: PlaylistSummaryDto[];
  hasMore: boolean;
  nextCursor?: string | null;
  nextOffset: number;
  paginationWarning?: string | null;
}

export interface TrackPageDto {
  items: TrackDto[];
  trackIds: string[];
  totalCount?: number | null;
  hasMore: boolean;
  nextCursor?: string | null;
  nextOffset: number;
  playlist?: PlaylistSummaryDto | null;
  paginationWarning?: string | null;
}

export interface PlaylistDetailSnapshotDto {
  playlist: PlaylistSummaryDto;
  trackIds: string[];
  tracks: Array<TrackDto | null>;
  unavailableIndices: number[];
  supportsCatalogBatch: boolean;
  catalogBatchSize: number;
  hasMorePagedTracks: boolean;
  nextCursor?: string | null;
}

export interface HydratedTrackSliceDto {
  offset: number;
  tracks: Array<TrackDto | null>;
  unavailableIndices: number[];
  hasMore: boolean;
  nextCursor?: string | null;
  nextOffset: number;
  paginationWarning?: string | null;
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
  sessions?: SourceSessionStateDto[];
  stateSeq?: number;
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

export async function fetchPlaybackState(): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('get_playback_state');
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

export async function subscribeSessionState(
  handler: (session: SourceSessionStateDto) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<SourceSessionStateDto>('session-changed', (event) => {
    handler(event.payload);
  });
}

export async function subscribeLoginState(
  handler: (snapshot: QrLoginSnapshotDto) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<QrLoginSnapshotDto>('login-changed', (event) => {
    handler(event.payload);
  });
}

export async function startQrLoginIpc(packageId: string): Promise<QrLoginSnapshotDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<QrLoginSnapshotDto>('start_qr_login', { packageId });
}

export async function cancelQrLoginIpc(): Promise<QrLoginSnapshotDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<QrLoginSnapshotDto | null>('cancel_qr_login');
}

export async function getQrLoginStateIpc(packageId: string): Promise<QrLoginSnapshotDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<QrLoginSnapshotDto>('get_qr_login_state', { packageId });
}

export async function startWebLoginIpc(packageId: string): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string>('start_web_login', { packageId });
}

export async function cancelWebLoginIpc(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('cancel_web_login');
}

export async function listLikedTracksIpc(params: {
  providerId: string;
  offset?: number;
  limit?: number;
  cursor?: string | null;
  refresh?: boolean;
}): Promise<TrackPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<TrackPageDto>('list_liked_tracks', {
    providerId: params.providerId,
    offset: params.offset ?? 0,
    limit: params.limit ?? 30,
    cursor: params.cursor ?? null,
    refresh: params.refresh ?? false,
  });
}

export async function listUserPlaylistsIpc(params: {
  providerId: string;
  kind: 'created' | 'saved';
  offset?: number;
  limit?: number;
  cursor?: string | null;
  refresh?: boolean;
}): Promise<PlaylistPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaylistPageDto>('list_user_playlists', {
    providerId: params.providerId,
    kind: params.kind,
    offset: params.offset ?? 0,
    limit: params.limit ?? 30,
    cursor: params.cursor ?? null,
    refresh: params.refresh ?? false,
  });
}

export async function getPlaylistDetailIpc(
  providerId: string,
  playlistId: string,
  metadataLimit = 30,
): Promise<PlaylistDetailSnapshotDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaylistDetailSnapshotDto>('get_playlist_detail', {
    providerId,
    playlistId,
    metadataLimit,
  });
}

export async function hydratePlaylistTracksIpc(params: {
  providerId: string;
  playlistId?: string | null;
  trackIds: string[];
  offset: number;
  limit?: number;
  cursor?: string | null;
}): Promise<HydratedTrackSliceDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<HydratedTrackSliceDto>('hydrate_playlist_tracks', {
    providerId: params.providerId,
    playlistId: params.playlistId ?? null,
    trackIds: params.trackIds,
    offset: params.offset,
    limit: params.limit ?? 30,
    cursor: params.cursor ?? null,
  });
}

export async function listAccountSessionsIpc(): Promise<SourceSessionStateDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<SourceSessionStateDto[]>('list_account_sessions');
}

export async function logoutSourceAccountIpc(
  packageId: string,
): Promise<SourceSessionStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<SourceSessionStateDto>('logout_source_account', { packageId });
}

export async function recheckSourceSessionIpc(
  packageId: string,
): Promise<SourceSessionStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<SourceSessionStateDto>('recheck_source_session', { packageId });
}

export async function fetchRegistryIndexIpc(): Promise<RegistryIndexDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<RegistryIndexDto>('fetch_registry_index');
}

export async function ensureOfficialSourceIpc(
  packageId: string,
  approveSha256?: string,
  forceCheckUpdate?: boolean,
): Promise<EnsureSourceOutcomeDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<EnsureSourceOutcomeDto>('ensure_official_source', {
    packageId,
    approveSha256: approveSha256 ?? null,
    forceCheckUpdate: forceCheckUpdate ?? false,
  });
}

export async function previewMeisourceFileIpc(
  path: string,
): Promise<SourceInstallPreviewDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<SourceInstallPreviewDto>('preview_meisource_file', { path });
}

export async function commitStagedSourceIpc(
  packageId: string,
  expectedSha256: string,
): Promise<InstalledSourceSummaryDto[] | null> {
  if (!isTauriRuntime()) return null;
  return invoke<InstalledSourceSummaryDto[]>('commit_staged_source', {
    packageId,
    expectedSha256,
  });
}

export async function selectSourceInstanceIpc(
  providerId: string,
  packageId: string,
): Promise<InstalledSourceSummaryDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<InstalledSourceSummaryDto>('select_source_instance', {
    providerId,
    packageId,
  });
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

export interface PluginConfigFieldDto { key: string; label: string; secret: boolean; required: boolean }

export async function getPluginConfigFieldsIpc(packageId: string): Promise<PluginConfigFieldDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke('get_plugin_config_fields', { packageId });
}

export async function updatePluginConfigIpc(packageId: string, changes: Record<string, string>): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('update_plugin_config', { packageId, changes });
}

export async function chooseMusicPathIpc(directory: boolean): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke('choose_music_path', { directory });
}

export async function toggleDesktopLyricsIpc(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('toggle_desktop_lyrics');
}
