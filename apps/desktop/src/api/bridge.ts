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

export interface AlbumSummaryDto {
  providerId: string;
  albumId: string;
  title: string;
  artworkUri?: string | null;
  artists: ArtistCredit[];
  trackCount?: number | null;
  description?: string | null;
  publishedAtMs?: number | null;
}

export interface AlbumPageDto {
  items: AlbumSummaryDto[];
  hasMore: boolean;
  nextCursor?: string | null;
  nextOffset: number;
  paginationWarning?: string | null;
}

export interface AlbumDetailSnapshotDto {
  album: AlbumSummaryDto;
  tracks: TrackDto[];
  hasMore: boolean;
  nextCursor?: string | null;
}

export interface ArtistSummaryDto {
  providerId: string;
  artistId: string;
  name: string;
  artworkUri?: string | null;
  description?: string | null;
  trackCount?: number | null;
  albumCount?: number | null;
}

export interface ArtistPageDto {
  items: ArtistSummaryDto[];
  hasMore: boolean;
  nextCursor?: string | null;
  nextOffset: number;
  paginationWarning?: string | null;
}

export interface ArtistDetailSnapshotDto {
  artist: ArtistSummaryDto;
  topTracks: TrackDto[];
  albums: AlbumSummaryDto[];
}

export interface AccountProfileDetailDto {
  accountId: string;
  nickname: string;
  avatarUrl?: string | null;
  signature?: string | null;
  level?: number | null;
  listenSongs?: number | null;
  follows?: number | null;
  followers?: number | null;
  playlistCount?: number | null;
  playlistSubscribedCount?: number | null;
}

export interface FeedCategoryDto {
  id: string;
  title: string;
}

export interface FeedCardItemDto {
  id: string;
  title: string;
  subtitle?: string | null;
  artworkUri?: string | null;
  detail?: string | null;
  targetKind: string;
  providerId: string;
  contentId: string;
  route?: string | null;
  track?: TrackDto | null;
}

export interface FeedSectionDto {
  id: string;
  title: string;
  layout: string;
  cards: FeedCardItemDto[];
}

export interface FeedPageDto {
  sections: FeedSectionDto[];
  categories: FeedCategoryDto[];
  hasMore: boolean;
  nextCursor?: string | null;
}

export interface DailyRecommendationsPageDto {
  title: string;
  description?: string | null;
  tracks: TrackDto[];
  reasons: Record<string, string>;
}

export interface SearchResultsPageDto {
  searchType: 'track' | 'playlist' | 'album' | 'artist';
  tracks: TrackDto[];
  playlists: PlaylistSummaryDto[];
  albums: AlbumSummaryDto[];
  artists: ArtistSummaryDto[];
  hasMore: boolean;
  nextCursor?: string | null;
  nextOffset: number;
  paginationWarning?: string | null;
}

export interface ResolvedLinkTargetDto {
  kind: string;
  providerId: string;
  contentId: string;
  route?: string | null;
}

export interface PodcastSummaryDto {
  providerId: string;
  podcastId: string;
  name: string;
  artworkUri?: string | null;
  description?: string | null;
  category?: string | null;
  hostName?: string | null;
  programCount: number;
  subscriberCount: number;
  playCount: number;
  isSubscribed: boolean;
}

export interface PodcastProgramItemDto {
  providerId: string;
  programId: string;
  podcastId: string;
  podcastName: string;
  title: string;
  artworkUri?: string | null;
  description?: string | null;
  durationMs: number;
  listenerCount: number;
  likedCount: number;
  mainSongId?: string | null;
  createTime?: number | null;
}

export interface PodcastHomeDataDto {
  categories: FeedCategoryDto[];
  featured: PodcastSummaryDto[];
  personalized: PodcastSummaryDto[];
}

export interface PodcastDetailDataDto {
  podcast: PodcastSummaryDto;
  programs: PodcastProgramItemDto[];
  hasMore: boolean;
  totalCount: number;
  nextOffset: number;
}

export interface RecentSongRecordDto {
  track: TrackDto;
  playedAtMs?: number | null;
  playCount?: number | null;
  sourceKind: 'local' | 'cloud';
}

export interface ListeningStatsSummaryDto {
  period: string;
  totalMinutes: number;
  listenedDays: number;
}

export interface AudioOutputDeviceInfoDto {
  name: string;
  isDefault: boolean;
}

export interface CommentRowDto {
  commentId: string;
  userId: string;
  nickname: string;
  avatarUrl?: string | null;
  content: string;
  time: number;
  timeStr?: string | null;
  liked: boolean;
  likedCount: number;
  replyCount: number;
}

export interface CommentPageDto {
  comments: CommentRowDto[];
  hasMore: boolean;
  cursor?: string | null;
  totalCount: number;
}

export interface PrivateConversationDto {
  id: string;
  peerId: string;
  peerName: string;
  peerAvatar?: string | null;
  lastMessageTime: number;
  summary: string;
  unreadCount: number;
  isOfficialGroup: boolean;
}

export interface PrivateMessageDto {
  id: string;
  fromId: string;
  fromName: string;
  time: number;
  text: string;
}

export interface CloudSongDto {
  id: string;
  name: string;
  artist: string;
  album: string;
  coverUrl?: string | null;
  durationMs: number;
  fileSize: number;
  bitrate: number;
  addTime: number;
}

export interface CloudPageDto {
  songs: CloudSongDto[];
  count: number;
  usedSize: number;
  maxSize: number;
  hasMore: boolean;
  nextOffset: number;
}

export interface AccountBindingDto {
  bindingType: number;
  bound: boolean;
  displayName: string;
}

export interface AccountDeviceDto {
  key: string;
  name: string;
  region: string;
  lastActiveTime: number;
  current: boolean;
  os: string;
}

export interface AccountSecuritySummaryDto {
  phoneMasked?: string | null;
  phoneBound: boolean;
  protectionEnabled?: boolean | null;
  deviceCount?: number | null;
  bindings: AccountBindingDto[];
  errors: string[];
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

export async function setDesktopLyricsLockedIpc(locked: boolean): Promise<boolean> {
  if (!isTauriRuntime()) return locked;
  return invoke<boolean>('set_desktop_lyrics_locked', { locked });
}

export async function focusMainWindowIpc(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('focus_main_window');
}

export async function toggleMiniPlayerIpc(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('toggle_mini_player');
}

// --- L11 / L12 Collections & Playlist Mutations ---

export async function listSavedAlbumsIpc(params: {
  providerId: string;
  offset?: number;
  limit?: number;
  cursor?: string | null;
}): Promise<AlbumPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<AlbumPageDto>('list_saved_albums', {
    providerId: params.providerId,
    offset: params.offset ?? 0,
    limit: params.limit ?? 30,
    cursor: params.cursor ?? null,
  });
}

export async function listFollowedArtistsIpc(params: {
  providerId: string;
  offset?: number;
  limit?: number;
  cursor?: string | null;
}): Promise<ArtistPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ArtistPageDto>('list_followed_artists', {
    providerId: params.providerId,
    offset: params.offset ?? 0,
    limit: params.limit ?? 30,
    cursor: params.cursor ?? null,
  });
}

export async function getAccountProfileIpc(
  providerId: string,
  accountId?: string,
): Promise<AccountProfileDetailDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<AccountProfileDetailDto | null>('get_account_profile', {
    providerId,
    accountId: accountId ?? null,
  });
}

export async function isTrackLikedIpc(providerId: string, trackId: string): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('is_track_liked', { providerId, trackId });
}

export async function setTrackLikedIpc(
  providerId: string,
  trackId: string,
  liked: boolean,
): Promise<boolean> {
  if (!isTauriRuntime()) return liked;
  return invoke<boolean>('set_track_liked', { providerId, trackId, liked });
}

export async function isCollectionSavedIpc(
  providerId: string,
  collectionType: 'playlist' | 'album' | 'artist',
  contentId: string,
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('is_collection_saved', { providerId, collectionType, contentId });
}

export async function setCollectionSavedIpc(
  providerId: string,
  collectionType: 'playlist' | 'album' | 'artist',
  contentId: string,
  saved: boolean,
): Promise<boolean> {
  if (!isTauriRuntime()) return saved;
  return invoke<boolean>('set_collection_saved', { providerId, collectionType, contentId, saved });
}

export async function createPlaylistIpc(
  providerId: string,
  title: string,
  description?: string,
  isPrivate = false,
): Promise<PlaylistSummaryDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaylistSummaryDto>('create_playlist', {
    providerId,
    title,
    description: description ?? null,
    private: isPrivate,
  });
}

export async function updatePlaylistIpc(
  providerId: string,
  playlistId: string,
  title: string,
  description?: string,
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('update_playlist', {
    providerId,
    playlistId,
    title,
    description: description ?? null,
  });
}

export async function deletePlaylistIpc(
  providerId: string,
  playlistId: string,
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('delete_playlist', { providerId, playlistId });
}

export async function playlistAddTracksIpc(
  providerId: string,
  playlistId: string,
  trackIds: string[],
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('playlist_add_tracks', { providerId, playlistId, trackIds });
}

export async function playlistRemoveTracksIpc(
  providerId: string,
  playlistId: string,
  trackIds: string[],
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('playlist_remove_tracks', { providerId, playlistId, trackIds });
}

export async function playlistReorderTracksIpc(
  providerId: string,
  playlistId: string,
  trackIds: string[],
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('playlist_reorder_tracks', { providerId, playlistId, trackIds });
}

// --- D10 / D11 / D12 Discovery, Search, Recent & Podcasts ---

export async function getHomeFeedIpc(
  providerId: string,
  refresh = false,
): Promise<FeedPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<FeedPageDto>('get_home_feed', { providerId, refresh });
}

export async function getDiscoverFeedIpc(
  providerId: string,
  categoryId?: string | null,
  cursor?: string | null,
): Promise<FeedPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<FeedPageDto>('get_discover_feed', {
    providerId,
    categoryId: categoryId ?? null,
    cursor: cursor ?? null,
  });
}

export async function getDailySongsIpc(
  providerId: string,
): Promise<DailyRecommendationsPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<DailyRecommendationsPageDto>('get_daily_songs', { providerId });
}

export async function getDiscoveryToplistsIpc(
  providerId: string,
): Promise<PlaylistSummaryDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<PlaylistSummaryDto[]>('get_discovery_toplists', { providerId });
}

export async function getPersonalRadioIpc(
  providerId: string,
  mode?: string,
): Promise<TrackDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<TrackDto[]>('get_personal_radio', { providerId, mode: mode ?? null });
}

export async function getIntelligenceTracksIpc(
  providerId: string,
  trackId: string,
  playlistId: string,
): Promise<TrackDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<TrackDto[]>('get_intelligence_tracks', { providerId, trackId, playlistId });
}

export async function searchCatalogIpc(params: {
  providerId: string;
  query: string;
  searchType?: 'track' | 'playlist' | 'album' | 'artist';
  offset?: number;
  limit?: number;
  cursor?: string | null;
}): Promise<SearchResultsPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<SearchResultsPageDto>('search_catalog', {
    providerId: params.providerId,
    query: params.query,
    searchType: params.searchType ?? 'track',
    offset: params.offset ?? 0,
    limit: params.limit ?? 30,
    cursor: params.cursor ?? null,
  });
}

export async function getSearchHotIpc(providerId: string): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  return invoke<string[]>('get_search_hot', { providerId });
}

export async function getSearchSuggestionsIpc(
  providerId: string,
  query: string,
): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  return invoke<string[]>('get_search_suggestions', { providerId, query });
}

export async function getAlbumDetailIpc(
  providerId: string,
  albumId: string,
): Promise<AlbumDetailSnapshotDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<AlbumDetailSnapshotDto>('get_album_detail', { providerId, albumId });
}

export async function getArtistDetailIpc(
  providerId: string,
  artistId: string,
): Promise<ArtistDetailSnapshotDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ArtistDetailSnapshotDto>('get_artist_detail', { providerId, artistId });
}

export async function resolveShareLinkIpc(
  providerId: string,
  url: string,
): Promise<ResolvedLinkTargetDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ResolvedLinkTargetDto | null>('resolve_share_link', { providerId, url });
}

export async function getRecentSongsIpc(
  providerId: string,
  limit = 50,
): Promise<RecentSongRecordDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<RecentSongRecordDto[]>('get_recent_songs', { providerId, limit });
}

export async function getListeningStatsIpc(
  providerId: string,
  period: 'Week' | 'Month' = 'Week',
): Promise<ListeningStatsSummaryDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ListeningStatsSummaryDto | null>('get_listening_stats', { providerId, period });
}

export async function reportPlaybackHistoryIpc(
  providerId: string,
  trackId: string,
  durationSec: number,
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('report_playback_history', { providerId, trackId, durationSec });
}

export async function getPodcastHomeIpc(providerId: string): Promise<PodcastHomeDataDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PodcastHomeDataDto>('get_podcast_home', { providerId });
}

export async function getSubscribedPodcastsIpc(
  providerId: string,
  offset = 0,
  limit = 30,
): Promise<PodcastSummaryDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<PodcastSummaryDto[]>('get_subscribed_podcasts', { providerId, offset, limit });
}

export async function getPodcastDetailIpc(
  providerId: string,
  podcastId: string,
  offset = 0,
  limit = 30,
): Promise<PodcastDetailDataDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PodcastDetailDataDto>('get_podcast_detail', {
    providerId,
    podcastId,
    offset,
    limit,
  });
}

export async function setPodcastSubscribedIpc(
  providerId: string,
  podcastId: string,
  subscribed: boolean,
): Promise<boolean> {
  if (!isTauriRuntime()) return subscribed;
  return invoke<boolean>('set_podcast_subscribed', { providerId, podcastId, subscribed });
}

// --- P11 Queue Editing, Quality, Alternate Version & Output Devices ---

export async function insertNextInQueueIpc(track: TrackDto): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('insert_next_in_queue', { track });
}

export async function appendToQueueIpc(track: TrackDto): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('append_to_queue', { track });
}

export async function removeFromQueueIpc(index: number): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('remove_from_queue', { index });
}

export async function reorderQueueIpc(
  from: number,
  to: number,
): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('reorder_queue', { from, to });
}

export async function clearQueueIpc(): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('clear_queue');
}

export async function getTrackQualitiesIpc(
  providerId: string,
  trackId: string,
): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  return invoke<string[]>('get_track_qualities', { providerId, trackId });
}

export async function getAlternateVersionsIpc(
  providerId: string,
  trackId: string,
): Promise<TrackDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<TrackDto[]>('get_alternate_versions', { providerId, trackId });
}

export async function setPreferredQualityIpc(quality: string | null): Promise<string | null> {
  if (!isTauriRuntime()) return quality;
  return invoke<string | null>('set_preferred_quality', { quality });
}

export async function switchPlaybackQualityIpc(
  quality: string | null,
): Promise<PlaybackEngineStateDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<PlaybackEngineStateDto>('switch_playback_quality', { quality });
}

export async function listAudioOutputDevicesIpc(): Promise<AudioOutputDeviceInfoDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<AudioOutputDeviceInfoDto[]>('list_audio_output_devices');
}

export async function selectAudioOutputDeviceIpc(deviceName: string | null): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('select_audio_output_device', { deviceName });
}

// --- R3 X10 / X11 / X12 / X13 ---

export async function getCommentsIpc(
  providerId: string,
  contentType: 'track' | 'album' | 'playlist' | 'program',
  contentId: string,
  sort: 'recommended' | 'hot' | 'time' = 'recommended',
  cursor?: string | null,
): Promise<CommentPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<CommentPageDto>('get_comments', {
    providerId,
    contentType,
    contentId,
    sort,
    cursor: cursor ?? null,
  });
}

export async function likeCommentIpc(
  providerId: string,
  contentType: 'track' | 'album' | 'playlist' | 'program',
  contentId: string,
  commentId: string,
  liked: boolean,
): Promise<boolean> {
  if (!isTauriRuntime()) return liked;
  return invoke<boolean>('like_comment', { providerId, contentType, contentId, commentId, liked });
}

export async function sendCommentIpc(
  providerId: string,
  contentType: 'track' | 'album' | 'playlist' | 'program',
  contentId: string,
  content: string,
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('send_comment', { providerId, contentType, contentId, content });
}

export async function getPrivateConversationsIpc(
  providerId: string,
  offset = 0,
  limit = 30,
): Promise<PrivateConversationDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<PrivateConversationDto[]>('get_private_conversations', { providerId, offset, limit });
}

export async function getPrivateMessagesIpc(
  providerId: string,
  userId: string,
  limit = 30,
): Promise<PrivateMessageDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<PrivateMessageDto[]>('get_private_messages', { providerId, userId, limit });
}

export async function sendPrivateTextIpc(
  providerId: string,
  userId: string,
  text: string,
): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('send_private_text', { providerId, userId, text });
}

export async function listCloudSongsIpc(
  providerId: string,
  offset = 0,
  limit = 30,
): Promise<CloudPageDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<CloudPageDto>('list_cloud_songs', { providerId, offset, limit });
}

export async function deleteCloudSongIpc(providerId: string, songId: string): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('delete_cloud_song', { providerId, songId });
}

export async function getSecuritySummaryIpc(
  providerId: string,
): Promise<AccountSecuritySummaryDto | null> {
  if (!isTauriRuntime()) return null;
  return invoke<AccountSecuritySummaryDto>('get_security_summary', { providerId });
}

export async function getAccountDevicesIpc(providerId: string): Promise<AccountDeviceDto[]> {
  if (!isTauriRuntime()) return [];
  return invoke<AccountDeviceDto[]>('get_account_devices', { providerId });
}
