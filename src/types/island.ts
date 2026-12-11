export interface EnabledModules {
  media: boolean;
  juiceWrld: boolean;
  lyrics: boolean;
  audioVisualizer: boolean;
  adaptiveGlow: boolean;
  controls: boolean;
  shelf: boolean;
  weather: boolean;
  system: boolean;
  gpuTelemetry: boolean;
  notifications: boolean;
  calendar: boolean;
  focus: boolean;
  clipboardToast: boolean;
  downloads: boolean;
  bluetooth: boolean;
  privacyDots: boolean;
  hotkeys: boolean;
}

export interface SystemMetricsVisibility {
  cpu: boolean;
  ram: boolean;
  gpu: boolean;
  network: boolean;
  battery: boolean;
}

export interface NotificationPrefs {
  enabled: boolean;
  durationSecs: number;
  privacyMode: boolean;
  groupByApp: boolean;
  deduplicateWindowSecs: number;
}

export interface WeatherConfig {
  locationQuery: string;
  unit: "celsius" | "fahrenheit" | string;
  refreshIntervalMins: number;
  autoDetect: boolean;
}

export interface AppSettings {
  startWithWindows: boolean;
  launchMinimized: boolean;
  theme: "obsidian" | "midnight" | "carbon" | string;
  accentColor: string;
  idleWidth: number;
  idleHeight: number;
  verticalOffset: number;
  horizontalOffset: number;
  monitorIndex: number;
  hideInFullscreen: boolean;
  animationIntensity: "fluid" | "subtle" | "reduced" | string;
  performanceMode: boolean;
  systemRefreshSecs: number;
  use24hClock: boolean;
  modules: EnabledModules;
  systemMetrics: SystemMetricsVisibility;
  notifications: NotificationPrefs;
  weather: WeatherConfig;
}

export interface MediaSnapshot {
  hasSession: boolean;
  isPlaying: boolean;
  status: string;
  title: string;
  artist: string;
  album: string;
  sourceApp: string;
  artworkDataUrl: string | null;
  positionSecs: number;
  durationSecs: number;
  canPlayPause: boolean;
  canNext: boolean;
  canPrevious: boolean;
  updatedAtMs: number;
}

export interface BatteryInfo {
  present: boolean;
  percent: number;
  isCharging: boolean;
  onAcPower: boolean;
  batterySaver: boolean;
  remainingMins: number | null;
}

export interface GpuInfo {
  available: boolean;
  name: string;
  percent: number;
  tempC: number | null;
}

export interface SystemSnapshot {
  cpuPercent: number;
  ramPercent: number;
  ramUsedGb: number;
  ramTotalGb: number;
  netDownKbps: number;
  netUpKbps: number;
  battery: BatteryInfo;
  gpu: GpuInfo;
  cpuHistory: number[];
  ramHistory: number[];
  gpuHistory: number[];
}

export interface HourlyForecastPoint {
  hourLabel: string;
  temperature: number;
  conditionCode: number;
  conditionIcon: string;
}

export interface WeatherSnapshot {
  available: boolean;
  location: string;
  temperature: number;
  feelsLike: number;
  high: number;
  low: number;
  humidity: number;
  windSpeed: number;
  unit: string;
  condition: string;
  conditionIcon: string;
  conditionCode: number;
  hourly: HourlyForecastPoint[];
  updatedAtIso: string;
  error: string | null;
}

export interface BluetoothDevice {
  id: string;
  name: string;
  connected: boolean;
  battery: number | null;
}

export interface BluetoothSnapshot {
  devices: BluetoothDevice[];
}

export interface PrivacySnapshot {
  micActive: boolean;
  micApps: string[];
  camActive: boolean;
  camApps: string[];
}

export interface ActiveDownload {
  id: string;
  filename: string;
  path: string;
  bytesDownloaded: number;
  speedKbps: number;
}

export interface CompletedDownload {
  filename: string;
  path: string;
  sizeBytes: number;
  finishedAtMs: number;
}

export interface DownloadSnapshot {
  active: ActiveDownload[];
  recent: CompletedDownload[];
}

export interface ClipboardEntry {
  id: string;
  text: string;
  preview: string;
  timestampMs: number;
}

export interface ShelfFile {
  id: string;
  path: string;
  name: string;
  ext: string;
  sizeBytes: number;
  isDir: boolean;
  addedAtMs: number;
}

export interface NotificationItem {
  id: string;
  appName: string;
  title: string;
  body: string;
  timestampMs: number;
  groupCount: number;
}

export interface CalendarEvent {
  id: string;
  title: string;
  startIso: string;
  endIso: string | null;
  location: string | null;
  color: string;
  source: string;
}

export interface CalendarSnapshot {
  events: CalendarEvent[];
  nextEvent: CalendarEvent | null;
  countdownLabel: string | null;
  minutesUntilNext: number | null;
}

export interface FocusSnapshot {
  active: boolean;
  running: boolean;
  mode: string;
  label: string;
  totalSecs: number;
  remainingSecs: number;
  completedSessions: number;
}

export interface ActivityBanner {
  id: string;
  kind: string;
  title: string;
  subtitle: string;
  accent: string | null;
  durationMs: number;
  actionPath?: string | null;
}

export interface MonitorInfo {
  index: number;
  name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  workTop: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export interface ControlsSnapshot {
  volumeAvailable: boolean;
  volume: number;
  muted: boolean;
  micAvailable: boolean;
  micMuted: boolean;
  brightnessAvailable: boolean;
  brightness: number;
}

export interface ControlsHudEvent {
  kind: "volume" | "brightness" | string;
  value: number;
  muted: boolean;
}

export interface InitialSnapshot {
  settings: AppSettings;
  media: MediaSnapshot;
  controls: ControlsSnapshot;
  system: SystemSnapshot;
  weather: WeatherSnapshot;
  bluetooth: BluetoothSnapshot;
  privacy: PrivacySnapshot;
  downloads: DownloadSnapshot;
  clipboardHistory: ClipboardEntry[];
  shelfFiles: ShelfFile[];
  notes: string;
  calendar: CalendarSnapshot;
  focus: FocusSnapshot;
  notifications: NotificationItem[];
  notificationAccess: string;
  isFullscreen: boolean;
}

export interface CapsuleRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface JuiceTrack {
  id: string;
  title: string;
  artist: string;
  album: string;
  era: string;
  category: string;
  length: string;
  path: string;
  streamUrl: string;
  artworkUrl: string | null;
  lyrics: string | null;
  hasSyncedLyrics: boolean;
}

export interface JuiceSearchResult {
  total: number;
  page: number;
  tracks: JuiceTrack[];
}

export type MediaSourceMode = "system" | "juice";

export type IslandMode =
  | "idle"
  | "music"
  | "expanded"
  | "notification"
  | "activity"
  | "hud"
  | "dropzone"
  | "focus";

export type ExpandedTab =
  | "media"
  | "controls"
  | "shelf"
  | "weather"
  | "system"
  | "calendar"
  | "focus";
