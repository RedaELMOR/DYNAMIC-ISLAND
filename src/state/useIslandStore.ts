import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  getInitialSnapshot,
  isTauriRuntime,
  subscribeIslandEvents,
} from "../api/tauri";
import type {
  ActivityBanner,
  AppSettings,
  BluetoothSnapshot,
  CalendarSnapshot,
  ClipboardEntry,
  ControlsHudEvent,
  ControlsSnapshot,
  DownloadSnapshot,
  ExpandedTab,
  FocusSnapshot,
  IslandMode,
  MediaSnapshot,
  NotificationItem,
  PrivacySnapshot,
  ShelfFile,
  SystemSnapshot,
  WeatherSnapshot,
} from "../types/island";

export const DEFAULT_SETTINGS: AppSettings = {
  startWithWindows: false,
  launchMinimized: false,
  theme: "obsidian",
  accentColor: "#9B7BFF",
  idleWidth: 216,
  idleHeight: 36,
  verticalOffset: 10,
  horizontalOffset: 0,
  monitorIndex: 0,
  hideInFullscreen: true,
  animationIntensity: "fluid",
  performanceMode: false,
  systemRefreshSecs: 2,
  use24hClock: true,
  modules: {
    media: true,
    juiceWrld: true,
    lyrics: true,
    audioVisualizer: true,
    adaptiveGlow: true,
    controls: true,
    shelf: true,
    weather: true,
    system: true,
    gpuTelemetry: true,
    notifications: true,
    calendar: true,
    focus: true,
    clipboardToast: true,
    downloads: true,
    bluetooth: true,
    privacyDots: true,
    hotkeys: true,
  },
  systemMetrics: {
    cpu: true,
    ram: true,
    gpu: true,
    network: true,
    battery: true,
  },
  notifications: {
    enabled: true,
    durationSecs: 5,
    privacyMode: false,
    groupByApp: true,
    deduplicateWindowSecs: 10,
  },
  weather: {
    locationQuery: "San Francisco",
    unit: "celsius",
    refreshIntervalMins: 15,
    autoDetect: true,
  },
};

const EMPTY_MEDIA: MediaSnapshot = {
  hasSession: false,
  isPlaying: false,
  status: "closed",
  title: "",
  artist: "",
  album: "",
  sourceApp: "",
  artworkDataUrl: null,
  positionSecs: 0,
  durationSecs: 0,
  canPlayPause: false,
  canNext: false,
  canPrevious: false,
  updatedAtMs: 0,
};

const EMPTY_CONTROLS: ControlsSnapshot = {
  volumeAvailable: true,
  volume: 50,
  muted: false,
  micAvailable: false,
  micMuted: false,
  brightnessAvailable: false,
  brightness: 70,
};

const EMPTY_SYSTEM: SystemSnapshot = {
  cpuPercent: 0,
  ramPercent: 0,
  ramUsedGb: 0,
  ramTotalGb: 0,
  netDownKbps: 0,
  netUpKbps: 0,
  battery: {
    present: false,
    percent: 100,
    isCharging: false,
    onAcPower: true,
    batterySaver: false,
    remainingMins: null,
  },
  gpu: {
    available: false,
    name: "",
    percent: 0,
    tempC: null,
  },
  cpuHistory: [],
  ramHistory: [],
  gpuHistory: [],
};

const EMPTY_WEATHER: WeatherSnapshot = {
  available: false,
  location: "Locating...",
  temperature: 0,
  feelsLike: 0,
  high: 0,
  low: 0,
  humidity: 0,
  windSpeed: 0,
  unit: "celsius",
  condition: "Unavailable",
  conditionIcon: "cloud",
  conditionCode: 3,
  hourly: [],
  updatedAtIso: "",
  error: null,
};

const EMPTY_CALENDAR: CalendarSnapshot = {
  events: [],
  nextEvent: null,
  countdownLabel: null,
  minutesUntilNext: null,
};

const EMPTY_FOCUS: FocusSnapshot = {
  active: false,
  running: false,
  mode: "focus",
  label: "Deep Focus",
  totalSecs: 1500,
  remainingSecs: 1500,
  completedSessions: 0,
};

export function useIslandStore() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [media, setMedia] = useState<MediaSnapshot>(EMPTY_MEDIA);
  const [spectrum, setSpectrum] = useState<number[]>([0, 0, 0, 0, 0, 0, 0, 0]);
  const [controls, setControls] = useState<ControlsSnapshot>(EMPTY_CONTROLS);
  const [system, setSystem] = useState<SystemSnapshot>(EMPTY_SYSTEM);
  const [weather, setWeather] = useState<WeatherSnapshot>(EMPTY_WEATHER);
  const [bluetooth, setBluetooth] = useState<BluetoothSnapshot>({ devices: [] });
  const [privacy, setPrivacy] = useState<PrivacySnapshot>({
    micActive: false,
    micApps: [],
    camActive: false,
    camApps: [],
  });
  const [downloads, setDownloads] = useState<DownloadSnapshot>({ active: [], recent: [] });
  const [clipboardHistory, setClipboardHistory] = useState<ClipboardEntry[]>([]);
  const [shelfFiles, setShelfFiles] = useState<ShelfFile[]>([]);
  const [notes, setNotes] = useState<string>("");
  const [calendar, setCalendar] = useState<CalendarSnapshot>(EMPTY_CALENDAR);
  const [focus, setFocus] = useState<FocusSnapshot>(EMPTY_FOCUS);
  const [notifications, setNotifications] = useState<NotificationItem[]>([]);
  const [notificationAccess, setNotificationAccess] = useState<string>("checking");
  const [isFullscreen, setIsFullscreen] = useState<boolean>(false);
  const [isFileDragging, setIsFileDragging] = useState<boolean>(false);

  const [isHovered, setIsHovered] = useState(false);
  const [isExpanded, setIsExpanded] = useState(false);
  const [isPinned, setIsPinned] = useState(false);
  const [activeTab, setActiveTab] = useState<ExpandedTab>("media");
  const [activeNotification, setActiveNotification] = useState<NotificationItem | null>(null);
  const [activeActivity, setActiveActivity] = useState<ActivityBanner | null>(null);
  const [activeHud, setActiveHud] = useState<ControlsHudEvent | null>(null);
  const [now, setNow] = useState(() => new Date());
  const [liveMediaPos, setLiveMediaPos] = useState(0);

  const notifTimerRef = useRef<number | null>(null);
  const activityTimerRef = useRef<number | null>(null);
  const hudTimerRef = useRef<number | null>(null);
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const hoveredRef = useRef(isHovered);
  hoveredRef.current = isHovered;

  const scheduleNotifClear = useCallback((durationMs: number) => {
    if (notifTimerRef.current) window.clearTimeout(notifTimerRef.current);
    notifTimerRef.current = window.setTimeout(() => {
      if (hoveredRef.current) {
        scheduleNotifClear(1600);
        return;
      }
      setActiveNotification(null);
    }, durationMs);
  }, []);

  const scheduleActivityClear = useCallback((durationMs: number) => {
    if (activityTimerRef.current) window.clearTimeout(activityTimerRef.current);
    activityTimerRef.current = window.setTimeout(() => {
      setActiveActivity(null);
    }, durationMs);
  }, []);

  const scheduleHudClear = useCallback((durationMs: number) => {
    if (hudTimerRef.current) window.clearTimeout(hudTimerRef.current);
    hudTimerRef.current = window.setTimeout(() => {
      setActiveHud(null);
    }, durationMs);
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) return;

    let unlisteners: Array<() => void> = [];
    let cancelled = false;

    getInitialSnapshot()
      .then((snap) => {
        if (cancelled) return;
        setSettings(snap.settings);
        setMedia(snap.media);
        setControls(snap.controls);
        setLiveMediaPos(snap.media.positionSecs);
        setSystem(snap.system);
        setWeather(snap.weather);
        setBluetooth(snap.bluetooth);
        setPrivacy(snap.privacy);
        setDownloads(snap.downloads);
        setClipboardHistory(snap.clipboardHistory);
        setShelfFiles(snap.shelfFiles);
        setNotes(snap.notes);
        setCalendar(snap.calendar);
        setFocus(snap.focus);
        setNotifications(snap.notifications);
        setNotificationAccess(snap.notificationAccess);
        setIsFullscreen(snap.isFullscreen);
      })
      .catch(() => {});

    subscribeIslandEvents({
      onMedia: (data) => {
        setMedia(data);
        setLiveMediaPos(data.positionSecs);
      },
      onSpectrum: (bands) => setSpectrum(bands),
      onControls: (data) => setControls(data),
      onControlsHud: (hud) => {
        setActiveHud(hud);
        scheduleHudClear(2200);
      },
      onSystem: (data) => setSystem(data),
      onWeather: (data) => setWeather(data),
      onBluetooth: (data) => setBluetooth(data),
      onPrivacy: (data) => setPrivacy(data),
      onDownloads: (data) => setDownloads(data),
      onClipboard: (entries) => setClipboardHistory(entries),
      onShelf: (files) => setShelfFiles(files),
      onNotes: (text) => setNotes(text),
      onFileDrag: (dragging) => setIsFileDragging(dragging),
      onNotification: (item) => {
        setNotifications((prev) => [item, ...prev.filter((p) => p.id !== item.id)].slice(0, 25));
        setActiveNotification(item);
        const secs = settingsRef.current.notifications.durationSecs || 5;
        scheduleNotifClear(secs * 1000);
      },
      onNotificationsCleared: () => {
        setNotifications([]);
        setActiveNotification(null);
      },
      onCalendar: (data) => setCalendar(data),
      onFocus: (data) => setFocus(data),
      onActivity: (banner) => {
        setActiveActivity(banner);
        scheduleActivityClear(banner.durationMs || 3500);
      },
      onSettings: (next) => setSettings(next),
      onFullscreen: (fs) => setIsFullscreen(fs),
    }).then((fns) => {
      if (cancelled) {
        fns.forEach((fn) => fn());
      } else {
        unlisteners = fns;
      }
    });

    return () => {
      cancelled = true;
      unlisteners.forEach((fn) => fn());
      if (notifTimerRef.current) window.clearTimeout(notifTimerRef.current);
      if (activityTimerRef.current) window.clearTimeout(activityTimerRef.current);
      if (hudTimerRef.current) window.clearTimeout(hudTimerRef.current);
    };
  }, [scheduleActivityClear, scheduleHudClear, scheduleNotifClear]);

  useEffect(() => {
    const id = window.setInterval(() => {
      setNow(new Date());
      setLiveMediaPos((prev) => {
        if (!media.isPlaying || media.durationSecs <= 0) return prev;
        return Math.min(media.durationSecs, prev + 1);
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [media.isPlaying, media.durationSecs]);

  const clearActiveNotification = useCallback(() => {
    if (notifTimerRef.current) window.clearTimeout(notifTimerRef.current);
    setActiveNotification(null);
  }, []);

  const clearActiveActivity = useCallback(() => {
    if (activityTimerRef.current) window.clearTimeout(activityTimerRef.current);
    setActiveActivity(null);
  }, []);

  const mode: IslandMode = useMemo(() => {
    if (isFileDragging && settings.modules.shelf) {
      return "dropzone";
    }
    if (isExpanded) {
      return activeTab === "focus" ? "focus" : "expanded";
    }
    if (activeNotification && settings.modules.notifications) {
      return "notification";
    }
    if (activeHud && settings.modules.controls) {
      return "hud";
    }
    if (activeActivity) {
      return "activity";
    }
    if (media.hasSession && media.isPlaying && settings.modules.media) {
      return "music";
    }
    return "idle";
  }, [
    isFileDragging,
    isExpanded,
    activeTab,
    activeNotification,
    activeHud,
    activeActivity,
    media.hasSession,
    media.isPlaying,
    settings.modules.shelf,
    settings.modules.media,
    settings.modules.controls,
    settings.modules.notifications,
  ]);

  const hiddenByFullscreen = isFullscreen && settings.hideInFullscreen;

  return {
    settings,
    setSettings,
    media: { ...media, positionSecs: liveMediaPos },
    spectrum,
    controls,
    system,
    weather,
    bluetooth,
    privacy,
    downloads,
    clipboardHistory,
    shelfFiles,
    notes,
    setNotes,
    calendar,
    focus,
    notifications,
    notificationAccess,
    isFullscreen,
    hiddenByFullscreen,
    isHovered,
    setIsHovered,
    isExpanded,
    setIsExpanded,
    isPinned,
    setIsPinned,
    activeTab,
    setActiveTab,
    activeNotification,
    clearActiveNotification,
    activeActivity,
    clearActiveActivity,
    activeHud,
    mode,
    now,
  };
}
