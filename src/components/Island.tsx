import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  Activity,
  Bell,
  Bluetooth,
  Calendar,
  CloudSun,
  ClipboardCheck,
  Disc3,
  Download,
  FolderPlus,
  GripHorizontal,
  Layers,
  Music,
  Pin,
  Pipette,
  Settings,
  SlidersHorizontal,
  Sun,
  Timer,
  Volume1,
  Volume2,
  VolumeX,
  X,
  Zap,
} from "lucide-react";
import {
  dismissNotification,
  focusPause,
  focusStart,
  mediaNext,
  mediaPlayPause,
  openPath,
  openSettingsWindow,
  reportCapsuleRect,
  setAllowKeyboardInput,
  setDraggingState,
  setHorizontalOffset,
  startColorPicker,
  subscribeIslandEvents,
} from "../api/tauri";
import { useIslandStore } from "../state/useIslandStore";
import { useJuicePlayer } from "../state/useJuicePlayer";
import type { ExpandedTab, MediaSourceMode } from "../types/island";
import { extractPaletteFromImage, type CoverPalette } from "../utils/color";
import {
  formatClock,
  formatCountdown,
  formatDateLong,
  formatTemp,
  getSpringTransition,
} from "../utils/format";
import { findActiveLyricIndex, parseSyncedLyrics } from "../utils/lyrics";
import { AudioVisualizer } from "./AudioVisualizer";
import { WeatherGlyph } from "./WeatherGlyph";
import { CalendarPanel } from "./panels/CalendarPanel";
import { ControlsPanel } from "./panels/ControlsPanel";
import { FocusPanel } from "./panels/FocusPanel";
import { MediaPanel } from "./panels/MediaPanel";
import { ShelfPanel } from "./panels/ShelfPanel";
import { SystemPanel } from "./panels/SystemPanel";
import { WeatherPanel } from "./panels/WeatherPanel";

export function Island() {
  const store = useIslandStore();
  const {
    settings,
    media,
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
    mode: baseMode,
    now,
  } = store;

  const juice = useJuicePlayer();
  const [mediaSource, setMediaSource] = useState<MediaSourceMode>("system");
  const [browsingJuice, setBrowsingJuice] = useState(false);
  const [coverPalette, setCoverPalette] = useState<CoverPalette | null>(null);

  const juiceActivePlaying =
    settings.modules.juiceWrld && juice.currentTrack !== null && juice.isPlaying;

  const mode = useMemo(() => {
    if (baseMode === "idle" && juiceActivePlaying) {
      return "music" as const;
    }
    return baseMode;
  }, [baseMode, juiceActivePlaying]);

  const syncedLines = useMemo(
    () => parseSyncedLyrics(juice.currentTrack?.lyrics),
    [juice.currentTrack?.lyrics]
  );
  const activeLyricIdx = useMemo(
    () => findActiveLyricIndex(syncedLines, juice.currentTime),
    [syncedLines, juice.currentTime]
  );

  const compactMusic = useMemo(() => {
    if (juiceActivePlaying && juice.currentTrack) {
      const lyricText =
        settings.modules.lyrics && syncedLines.length > 0 && activeLyricIdx >= 0
          ? syncedLines[activeLyricIdx].text
          : null;
      return {
        title: lyricText || juice.currentTrack.title,
        artwork: juice.currentTrack.artworkUrl,
        playing: juice.isPlaying,
        isJuice: true,
      };
    }
    return {
      title: media.title || media.sourceApp || "Now Playing",
      artwork: media.artworkDataUrl,
      playing: media.isPlaying,
      isJuice: false,
    };
  }, [
    juiceActivePlaying,
    juice.currentTrack,
    juice.isPlaying,
    media,
    settings.modules.lyrics,
    syncedLines,
    activeLyricIdx,
  ]);

  const shellRef = useRef<HTMLDivElement | null>(null);
  const collapseTimerRef = useRef<number | null>(null);
  const lastSyncMsRef = useRef<number>(0);
  const dragRef = useRef<{
    active: boolean;
    startScreenX: number;
    startOffset: number;
    moved: boolean;
  }>({ active: false, startScreenX: 0, startOffset: 0, moved: false });

  const reducedMotion =
    settings.performanceMode || settings.animationIntensity === "reduced";

  // Sample dual-color gradient palette from active album/video cover art
  useEffect(() => {
    if (!settings.modules.adaptiveGlow || !compactMusic.playing || !compactMusic.artwork) {
      setCoverPalette(null);
      return;
    }
    let cancelled = false;
    extractPaletteFromImage(compactMusic.artwork).then((palette) => {
      if (!cancelled) setCoverPalette(palette);
    });
    return () => {
      cancelled = true;
    };
  }, [settings.modules.adaptiveGlow, compactMusic.playing, compactMusic.artwork]);

  const effectiveAccent = coverPalette?.primary || settings.accentColor;
  const effectiveSecondary = coverPalette?.secondary || "#61DFFF";

  useEffect(() => {
    document.documentElement.dataset.theme = settings.theme;
    document.documentElement.style.setProperty("--accent", effectiveAccent);
    document.documentElement.style.setProperty("--accent-2", effectiveSecondary);
  }, [settings.theme, effectiveAccent, effectiveSecondary]);

  const availableTabs = useMemo(() => {
    const tabs: Array<{ id: ExpandedTab; label: string; icon: typeof Music }> = [];
    if (settings.modules.media) tabs.push({ id: "media", label: "Media", icon: Music });
    if (settings.modules.controls) {
      tabs.push({ id: "controls", label: "Controls", icon: SlidersHorizontal });
    }
    if (settings.modules.shelf) tabs.push({ id: "shelf", label: "Shelf", icon: Layers });
    if (settings.modules.weather) tabs.push({ id: "weather", label: "Weather", icon: CloudSun });
    if (settings.modules.system) tabs.push({ id: "system", label: "System", icon: Activity });
    if (settings.modules.calendar) {
      tabs.push({ id: "calendar", label: "Agenda", icon: Calendar });
    }
    if (settings.modules.focus) tabs.push({ id: "focus", label: "Focus", icon: Timer });
    return tabs;
  }, [settings.modules]);

  useEffect(() => {
    if (availableTabs.length > 0 && !availableTabs.some((t) => t.id === activeTab)) {
      setActiveTab(availableTabs[0].id);
    }
  }, [availableTabs, activeTab, setActiveTab]);

  // Global hotkey bindings (Alt+Space, Alt+Shift+P/N/F/C)
  const focusRunningRef = useRef(focus.running);
  focusRunningRef.current = focus.running;
  const juicePlayingRef = useRef(juiceActivePlaying);
  juicePlayingRef.current = juiceActivePlaying;
  const juiceRef = useRef(juice);
  juiceRef.current = juice;

  useEffect(() => {
    let unsubs: Array<() => void> = [];
    subscribeIslandEvents({
      onHotkey: (action) => {
        if (action === "toggle-island") {
          setIsExpanded((prev) => !prev);
        } else if (action === "play-pause") {
          if (juicePlayingRef.current || juiceRef.current.currentTrack) {
            juiceRef.current.togglePlay();
          } else {
            mediaPlayPause().catch(() => {});
          }
        } else if (action === "next-track") {
          if (juicePlayingRef.current || juiceRef.current.currentTrack) {
            juiceRef.current.next().catch(() => {});
          } else {
            mediaNext().catch(() => {});
          }
        } else if (action === "toggle-focus") {
          if (focusRunningRef.current) {
            focusPause().catch(() => {});
          } else {
            focusStart().catch(() => {});
          }
        } else if (action === "color-picker") {
          setIsExpanded(false);
          startColorPicker().catch(() => {});
        }
      },
    }).then((fns) => {
      unsubs = fns;
    });
    return () => unsubs.forEach((fn) => fn());
  }, [setIsExpanded]);

  const targetDimensions = useMemo(() => {
    switch (mode) {
      case "dropzone":
        return { width: 344, height: 84, radius: 26 };
      case "expanded": {
        const isJuiceBrowse =
          activeTab === "media" && mediaSource === "juice" && browsingJuice;
        const h = isJuiceBrowse
          ? 308
          : activeTab === "controls"
            ? 248
            : activeTab === "shelf"
              ? 258
              : 246;
        return { width: 556, height: h, radius: 28 };
      }
      case "focus":
        return { width: 556, height: 238, radius: 28 };
      case "notification":
        return { width: 382, height: 76, radius: 24 };
      case "hud":
        return { width: 332, height: 48, radius: 999 };
      case "activity":
        return { width: 326, height: 58, radius: 22 };
      case "music": {
        const w = Math.max(settings.idleWidth + 72, 288);
        return { width: w, height: Math.max(settings.idleHeight, 38), radius: 999 };
      }
      case "idle":
      default: {
        const extra =
          (focus.active ? 32 : 0) +
          (privacy.micActive || privacy.camActive ? 18 : 0);
        return {
          width: settings.idleWidth + extra,
          height: settings.idleHeight,
          radius: 999,
        };
      }
    }
  }, [
    mode,
    activeTab,
    mediaSource,
    browsingJuice,
    settings.idleWidth,
    settings.idleHeight,
    focus.active,
    privacy.micActive,
    privacy.camActive,
  ]);

  const syncRect = useCallback((force = false) => {
    const el = shellRef.current;
    if (!el) return;
    const nowMs = performance.now();
    if (!force && nowMs - lastSyncMsRef.current < 36) return;
    lastSyncMsRef.current = nowMs;
    const r = el.getBoundingClientRect();
    reportCapsuleRect({
      x: r.left,
      y: r.top,
      width: r.width,
      height: r.height,
    }).catch(() => {});
  }, []);

  useEffect(() => {
    const el = shellRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => syncRect(true));
    ro.observe(el);
    syncRect(true);
    return () => ro.disconnect();
  }, [syncRect, settings.verticalOffset, targetDimensions]);

  const scheduleCollapseIfUnpinned = useCallback(() => {
    setIsHovered(false);
    const keepForInput = browsingJuice || activeTab === "shelf";
    if (isExpanded && !isPinned && !dragRef.current.active && !keepForInput) {
      if (collapseTimerRef.current) window.clearTimeout(collapseTimerRef.current);
      collapseTimerRef.current = window.setTimeout(() => {
        setAllowKeyboardInput(false).catch(() => {});
        setIsExpanded(false);
      }, 360);
    }
  }, [isExpanded, isPinned, browsingJuice, activeTab, setIsHovered, setIsExpanded]);

  useEffect(() => {
    let unsubs: Array<() => void> = [];
    subscribeIslandEvents({
      onCursorOutside: () => scheduleCollapseIfUnpinned(),
    }).then((fns) => {
      unsubs = fns;
    });
    return () => unsubs.forEach((fn) => fn());
  }, [scheduleCollapseIfUnpinned]);

  useEffect(() => {
    const clearDrag = () => {
      if (!dragRef.current.active) return;
      dragRef.current.active = false;
      setDraggingState(false).catch(() => {});
    };
    window.addEventListener("pointercancel", clearDrag);
    window.addEventListener("blur", clearDrag);
    return () => {
      window.removeEventListener("pointercancel", clearDrag);
      window.removeEventListener("blur", clearDrag);
    };
  }, []);

  const handleMouseEnter = () => {
    if (collapseTimerRef.current) {
      window.clearTimeout(collapseTimerRef.current);
      collapseTimerRef.current = null;
    }
    setIsHovered(true);
  };

  const handleMouseLeave = () => {
    scheduleCollapseIfUnpinned();
  };

  const handleStartDrag = (e: ReactPointerEvent<HTMLElement>) => {
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = {
      active: true,
      startScreenX: e.screenX,
      startOffset: settings.horizontalOffset,
      moved: false,
    };
    setDraggingState(true).catch(() => {});
  };

  const handleMoveDrag = (e: ReactPointerEvent<HTMLElement>) => {
    if (!dragRef.current.active) return;
    const dx = e.screenX - dragRef.current.startScreenX;
    if (!dragRef.current.moved && Math.abs(dx) <= 4) return;
    dragRef.current.moved = true;
    const nextOffset = Math.round(dragRef.current.startOffset + dx);
    setHorizontalOffset(nextOffset, false).catch(() => {});
  };

  const handleEndDrag = (e: ReactPointerEvent<HTMLElement>) => {
    if (!dragRef.current.active) return;
    const wasMoved = dragRef.current.moved;
    const dx = e.screenX - dragRef.current.startScreenX;
    dragRef.current.active = false;
    setDraggingState(false).catch(() => {});
    if (wasMoved) {
      const finalOffset = Math.round(dragRef.current.startOffset + dx);
      setHorizontalOffset(finalOffset, true).catch(() => {});
    }
  };

  const handleCompactClick = () => {
    if (mode === "music" && settings.modules.media) {
      setActiveTab("media");
      if (compactMusic.isJuice) {
        setMediaSource("juice");
      }
    } else if (focus.active && settings.modules.focus) {
      setActiveTab("focus");
    }
    setIsExpanded(true);
  };

  const privacyDots =
    settings.modules.privacyDots && (privacy.micActive || privacy.camActive) ? (
      <span className="privacy-dots" title="Active privacy sensors">
        {privacy.micActive && (
          <span className="privacy-dot mic" title={`Mic: ${privacy.micApps.join(", ")}`} />
        )}
        {privacy.camActive && (
          <span className="privacy-dot cam" title={`Camera: ${privacy.camApps.join(", ")}`} />
        )}
      </span>
    ) : null;

  const spring = getSpringTransition(settings.animationIntensity, settings.performanceMode);

  if (hiddenByFullscreen) {
    return <div className="island-stage" />;
  }

  return (
    <div className="island-stage" style={{ paddingTop: settings.verticalOffset }}>
      <motion.div
        ref={shellRef}
        className={`island-shell ${isExpanded ? "is-expanded" : ""} ${isHovered ? "is-hovered" : ""} ${mode === "music" ? "is-music-live" : ""} ${mode === "idle" ? "is-chill-idle" : ""} ${mode === "dropzone" ? "is-dropzone" : ""}`}
        onMouseEnter={handleMouseEnter}
        onMouseLeave={handleMouseLeave}
        initial={false}
        animate={{
          width: targetDimensions.width,
          height: targetDimensions.height,
          borderRadius: targetDimensions.radius,
          scale: !isExpanded && isHovered && !reducedMotion ? 1.022 : 1,
        }}
        transition={spring}
        onUpdate={() => syncRect(false)}
        onAnimationComplete={() => syncRect(true)}
      >
        <div className="island-top-sheen" />
        {(mode === "music" || (isExpanded && compactMusic.playing)) &&
          settings.modules.adaptiveGlow && <div className="island-cover-gradient" />}
        {(isExpanded ||
          mode === "notification" ||
          mode === "activity" ||
          mode === "hud" ||
          mode === "dropzone") && <div className="island-accent-bloom" />}

        <AnimatePresence mode="wait" initial={false}>
          {mode === "dropzone" && (
            <motion.div
              key="dropzone"
              className="dropzone-wrap"
              initial={reducedMotion ? false : { opacity: 0, scale: 0.96 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={reducedMotion ? undefined : { opacity: 0, scale: 0.96 }}
              transition={{ duration: 0.14 }}
            >
              <FolderPlus size={22} color="var(--accent)" />
              <div>
                <div className="banner-title">Drop to Pin on Shelf</div>
                <div className="banner-body">Release files to keep them floating handy</div>
              </div>
            </motion.div>
          )}

          {mode === "idle" && (
            <motion.div
              key="idle"
              className="compact-row"
              onClick={handleCompactClick}
              initial={reducedMotion ? false : { opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={reducedMotion ? undefined : { opacity: 0 }}
              transition={{ duration: 0.14 }}
            >
              <div className="compact-left">
                <span className="status-dot chill" />
                <span className="compact-clock tabular">
                  {formatClock(now, settings.use24hClock)}
                </span>
              </div>

              <div className="compact-right">
                {focus.active && settings.modules.focus ? (
                  <span className="compact-chip tabular" style={{ color: effectiveAccent }}>
                    <Timer size={12} />
                    <strong>{formatCountdown(focus.remainingSecs)}</strong>
                  </span>
                ) : weather.available && settings.modules.weather ? (
                  <span className="compact-chip tabular">
                    <WeatherGlyph icon={weather.conditionIcon} size={13} />
                    <strong>{formatTemp(weather.temperature, weather.unit)}</strong>
                  </span>
                ) : (
                  <span className="compact-chip chill-date">{formatDateLong(now)}</span>
                )}
                {privacyDots}
              </div>
            </motion.div>
          )}

          {mode === "music" && (
            <motion.div
              key="music"
              className="compact-row"
              onClick={handleCompactClick}
              initial={reducedMotion ? false : { opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={reducedMotion ? undefined : { opacity: 0 }}
              transition={{ duration: 0.15 }}
            >
              <div className="compact-left">
                {compactMusic.artwork ? (
                  <img src={compactMusic.artwork} alt="" className="compact-art" />
                ) : (
                  <div className="compact-art-fallback">
                    <Disc3 size={13} />
                  </div>
                )}
                <span className="compact-track-title truncate">{compactMusic.title}</span>
              </div>

              <div className="compact-right">
                <AudioVisualizer
                  playing={compactMusic.playing}
                  reduced={reducedMotion}
                  spectrum={settings.modules.audioVisualizer ? spectrum : undefined}
                  bars={6}
                />
                {privacyDots}
              </div>
            </motion.div>
          )}

          {mode === "notification" && activeNotification && (
            <motion.div
              key={`notif-${activeNotification.id}`}
              className="banner-wrap"
              initial={reducedMotion ? false : { opacity: 0, y: -4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={reducedMotion ? undefined : { opacity: 0, y: -4 }}
              transition={{ duration: 0.16 }}
            >
              <div className="banner-icon">
                <Bell size={18} />
              </div>
              <div
                className="banner-copy"
                style={{ cursor: "pointer" }}
                onClick={() => {
                  clearActiveNotification();
                  setIsExpanded(true);
                }}
              >
                <div className="banner-meta">
                  <span className="truncate">{activeNotification.appName}</span>
                  {activeNotification.groupCount > 1 && (
                    <span className="banner-badge">+{activeNotification.groupCount - 1}</span>
                  )}
                </div>
                <div className="banner-title truncate">{activeNotification.title}</div>
                {activeNotification.body && (
                  <div className="banner-body truncate">{activeNotification.body}</div>
                )}
              </div>
              <button
                className="icon-btn"
                onClick={() => {
                  dismissNotification(activeNotification.id).catch(() => {});
                  clearActiveNotification();
                }}
                title="Dismiss notification"
              >
                <X size={14} />
              </button>
            </motion.div>
          )}

          {mode === "hud" && activeHud && (
            <motion.div
              key={`hud-${activeHud.kind}`}
              className="hud-bar-wrap"
              onClick={() => {
                setActiveTab("controls");
                setIsExpanded(true);
              }}
              initial={reducedMotion ? false : { opacity: 0, scale: 0.96 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={reducedMotion ? undefined : { opacity: 0, scale: 0.96 }}
              transition={{ duration: 0.14 }}
            >
              <div
                className={`hud-icon ${activeHud.kind === "brightness" ? "sun" : activeHud.muted ? "muted" : ""}`}
              >
                {activeHud.kind === "brightness" ? (
                  <motion.div
                    animate={reducedMotion ? false : { rotate: activeHud.value * 1.8 }}
                    transition={{ type: "spring", stiffness: 420, damping: 30 }}
                    style={{ display: "flex" }}
                  >
                    <Sun size={16} />
                  </motion.div>
                ) : activeHud.muted || activeHud.value === 0 ? (
                  <VolumeX size={16} />
                ) : activeHud.value < 45 ? (
                  <Volume1 size={16} />
                ) : (
                  <Volume2 size={16} />
                )}
              </div>

              <div className="hud-track">
                <motion.div
                  className={`hud-fill ${activeHud.kind === "brightness" ? "brightness" : "volume"} ${activeHud.muted ? "is-muted" : ""}`}
                  initial={false}
                  animate={{ width: `${activeHud.muted ? 0 : activeHud.value}%` }}
                  transition={
                    reducedMotion
                      ? { duration: 0.08 }
                      : { type: "spring", stiffness: 520, damping: 38, mass: 0.45 }
                  }
                />
              </div>

              <span className="hud-value tabular">
                {activeHud.muted ? "Mute" : `${activeHud.value}%`}
              </span>
            </motion.div>
          )}

          {mode === "activity" && activeActivity && (
            <motion.div
              key={`act-${activeActivity.id}`}
              className="banner-wrap"
              style={{ padding: "8px 14px" }}
              initial={reducedMotion ? false : { opacity: 0, scale: 0.96 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={reducedMotion ? undefined : { opacity: 0, scale: 0.96 }}
              transition={{ duration: 0.15 }}
            >
              {activeActivity.kind === "color" && activeActivity.accent ? (
                <div
                  className="color-swatch-box"
                  style={{ background: activeActivity.accent }}
                />
              ) : (
                <div
                  className="banner-icon"
                  style={{
                    width: 30,
                    height: 30,
                    borderRadius: 9,
                    color: activeActivity.accent || effectiveAccent,
                  }}
                >
                  {activeActivity.kind === "clipboard" ? (
                    <ClipboardCheck size={15} />
                  ) : activeActivity.kind === "bluetooth" ? (
                    <Bluetooth size={15} />
                  ) : activeActivity.kind === "download" ? (
                    <Download size={15} />
                  ) : activeActivity.kind === "color-picker" ? (
                    <Pipette size={15} />
                  ) : (
                    <Zap size={15} />
                  )}
                </div>
              )}

              <div
                className="banner-copy"
                style={{ cursor: activeActivity.actionPath ? "pointer" : "default" }}
                onClick={() => {
                  if (activeActivity.actionPath) {
                    openPath(activeActivity.actionPath).catch(() => {});
                    clearActiveActivity();
                  }
                }}
              >
                <div className="banner-title truncate" style={{ fontSize: 12.5 }}>
                  {activeActivity.title}
                </div>
                <div className="banner-body truncate" style={{ fontSize: 11 }}>
                  {activeActivity.actionPath ? `Open: ${activeActivity.subtitle}` : activeActivity.subtitle}
                </div>
              </div>
              <button
                className="icon-btn"
                style={{ width: 24, height: 24 }}
                onClick={clearActiveActivity}
                title="Dismiss"
              >
                <X size={12} />
              </button>
            </motion.div>
          )}

          {(mode === "expanded" || mode === "focus") && (
            <motion.div
              key="expanded"
              className="expanded-container"
              initial={reducedMotion ? false : { opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={reducedMotion ? undefined : { opacity: 0 }}
              transition={{ duration: 0.16 }}
            >
              <div className="expanded-header">
                <div className="tab-strip" role="tablist">
                  {availableTabs.map((tab) => {
                    const Icon = tab.icon;
                    return (
                      <button
                        key={tab.id}
                        role="tab"
                        aria-selected={activeTab === tab.id}
                        className={`tab-pill ${activeTab === tab.id ? "active" : ""}`}
                        onClick={() => setActiveTab(tab.id)}
                      >
                        <Icon size={12} />
                        <span>{tab.label}</span>
                      </button>
                    );
                  })}
                </div>

                <div className="header-actions">
                  <button
                    className="icon-btn drag-grip"
                    onPointerDown={handleStartDrag}
                    onPointerMove={handleMoveDrag}
                    onPointerUp={handleEndDrag}
                    title="Drag horizontally to reposition (snaps to center)"
                  >
                    <GripHorizontal size={14} />
                  </button>
                  <button
                    className={`icon-btn ${isPinned ? "active" : ""}`}
                    onClick={() => setIsPinned((p) => !p)}
                    title={isPinned ? "Unpin panel" : "Pin panel open"}
                  >
                    <Pin size={13} />
                  </button>
                  <button
                    className="icon-btn"
                    onClick={() => openSettingsWindow().catch(() => {})}
                    title="Open Settings"
                  >
                    <Settings size={13} />
                  </button>
                  <button
                    className="icon-btn"
                    onClick={() => {
                      setIsPinned(false);
                      setBrowsingJuice(false);
                      setAllowKeyboardInput(false).catch(() => {});
                      setIsExpanded(false);
                    }}
                    title="Collapse"
                  >
                    <X size={14} />
                  </button>
                </div>
              </div>

              <div className="panel-body">
                {activeTab === "media" && (
                  <MediaPanel
                    media={media}
                    spectrum={settings.modules.audioVisualizer ? spectrum : []}
                    juice={juice}
                    sourceMode={mediaSource}
                    setSourceMode={setMediaSource}
                    juiceEnabled={settings.modules.juiceWrld}
                    lyricsEnabled={settings.modules.lyrics}
                    browsingJuice={browsingJuice}
                    setBrowsingJuice={setBrowsingJuice}
                    reducedMotion={reducedMotion}
                  />
                )}
                {activeTab === "controls" && (
                  <ControlsPanel
                    controls={controls}
                    bluetooth={bluetooth}
                    privacy={privacy}
                    reducedMotion={reducedMotion}
                    onCollapse={() => setIsExpanded(false)}
                  />
                )}
                {activeTab === "shelf" && (
                  <ShelfPanel
                    shelfFiles={shelfFiles}
                    clipboardHistory={clipboardHistory}
                    downloads={downloads}
                    notes={notes}
                    setNotes={setNotes}
                  />
                )}
                {activeTab === "weather" && <WeatherPanel weather={weather} />}
                {activeTab === "system" && (
                  <SystemPanel
                    system={system}
                    visible={settings.systemMetrics}
                    gpuEnabled={settings.modules.gpuTelemetry}
                  />
                )}
                {activeTab === "calendar" && (
                  <CalendarPanel
                    calendar={calendar}
                    now={now}
                    use24h={settings.use24hClock}
                  />
                )}
                {activeTab === "focus" && (
                  <FocusPanel focus={focus} accentColor={effectiveAccent} />
                )}
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </motion.div>
    </div>
  );
}
