import { useMemo, useState, type FormEvent, type MouseEvent } from "react";
import {
  AlignLeft,
  Disc3,
  Loader2,
  Pause,
  Play,
  Radio,
  RefreshCw,
  Search,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import { AnimatePresence, motion } from "framer-motion";
import {
  mediaNext,
  mediaPlayPause,
  mediaPrevious,
  mediaRefresh,
  mediaSeek,
  setAllowKeyboardInput,
} from "../../api/tauri";
import type { JuicePlayerController } from "../../state/useJuicePlayer";
import type { MediaSnapshot, MediaSourceMode } from "../../types/island";
import { formatDuration } from "../../utils/format";
import { findActiveLyricIndex, parseSyncedLyrics } from "../../utils/lyrics";
import { AudioVisualizer } from "../AudioVisualizer";

interface Props {
  media: MediaSnapshot;
  spectrum: number[];
  juice: JuicePlayerController;
  sourceMode: MediaSourceMode;
  setSourceMode: (mode: MediaSourceMode) => void;
  juiceEnabled: boolean;
  lyricsEnabled: boolean;
  browsingJuice: boolean;
  setBrowsingJuice: (open: boolean) => void;
  reducedMotion: boolean;
}

const CATEGORIES = [
  { id: "all", label: "All" },
  { id: "released", label: "Released" },
  { id: "unreleased", label: "Unreleased" },
  { id: "recording_session", label: "Sessions" },
];

export function MediaPanel({
  media,
  spectrum,
  juice,
  sourceMode,
  setSourceMode,
  juiceEnabled,
  lyricsEnabled,
  browsingJuice,
  setBrowsingJuice,
  reducedMotion,
}: Props) {
  const [showLyrics, setShowLyrics] = useState(false);
  const effectiveSource: MediaSourceMode = juiceEnabled ? sourceMode : "system";

  const syncedLines = useMemo(
    () => parseSyncedLyrics(juice.currentTrack?.lyrics),
    [juice.currentTrack?.lyrics]
  );

  const activeLyricIdx = useMemo(
    () => findActiveLyricIndex(syncedLines, juice.currentTime),
    [syncedLines, juice.currentTime]
  );

  const handleSystemSeek = (e: MouseEvent<HTMLDivElement>) => {
    if (media.durationSecs <= 0) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    mediaSeek(ratio * media.durationSecs).catch(() => {});
  };

  const handleJuiceSeek = (e: MouseEvent<HTMLDivElement>) => {
    if (juice.duration <= 0) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    juice.seek(ratio * juice.duration);
  };

  const handleSearchSubmit = (e: FormEvent) => {
    e.preventDefault();
    juice.runSearch().catch(() => {});
  };

  const sourceSwitcher = juiceEnabled ? (
    <div className="media-source-bar">
      <div className="mini-segmented">
        <button
          className={`mini-seg-btn ${effectiveSource === "system" ? "active" : ""}`}
          onClick={() => {
            setBrowsingJuice(false);
            setShowLyrics(false);
            setAllowKeyboardInput(false).catch(() => {});
            setSourceMode("system");
          }}
        >
          System
        </button>
        <button
          className={`mini-seg-btn ${effectiveSource === "juice" ? "active" : ""}`}
          onClick={() => setSourceMode("juice")}
        >
          Juice WRLD API
        </button>
      </div>

      {effectiveSource === "juice" && (
        <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
          {lyricsEnabled && juice.currentTrack?.lyrics && !browsingJuice && (
            <button
              className={`mini-action-btn ${showLyrics ? "active" : ""}`}
              onClick={() => setShowLyrics((s) => !s)}
              title="Toggle synced lyrics"
            >
              <AlignLeft size={11} />
              Lyrics
            </button>
          )}
          <button
            className="mini-action-btn"
            onClick={() => {
              setBrowsingJuice(false);
              juice.playRandom().catch(() => {});
            }}
            title="Play random track from Juice WRLD Radio"
          >
            <Radio size={11} />
            Radio
          </button>
          <button
            className={`mini-action-btn ${browsingJuice ? "active" : ""}`}
            onClick={() => {
              const nextOpen = !browsingJuice;
              setBrowsingJuice(nextOpen);
              if (!nextOpen) {
                setAllowKeyboardInput(false).catch(() => {});
              } else if (juice.searchResults.length === 0) {
                juice.runSearch("", juice.category).catch(() => {});
              }
            }}
            title="Search Juice WRLD catalog"
          >
            <Search size={11} />
            {browsingJuice ? "Player" : "Browse"}
          </button>
        </div>
      )}
    </div>
  ) : null;

  if (effectiveSource === "juice") {
    if (browsingJuice) {
      return (
        <div className="media-panel">
          {sourceSwitcher}
          <form className="juice-search-row" onSubmit={handleSearchSubmit}>
            <Search size={13} color="#9295A3" />
            <input
              className="juice-search-input"
              placeholder="Search 2,800+ Juice WRLD tracks..."
              value={juice.query}
              onChange={(e) => juice.setQuery(e.target.value)}
              onFocus={() => setAllowKeyboardInput(true).catch(() => {})}
              onBlur={() => setAllowKeyboardInput(false).catch(() => {})}
            />
            <button type="submit" className="mini-action-btn active">
              Go
            </button>
          </form>

          <div className="juice-cat-row">
            {CATEGORIES.map((c) => (
              <button
                key={c.id}
                className={`juice-cat-pill ${juice.category === c.id ? "active" : ""}`}
                onClick={() => {
                  juice.setCategory(c.id);
                  juice.runSearch(juice.query, c.id).catch(() => {});
                }}
              >
                {c.label}
              </button>
            ))}
          </div>

          <div className="juice-results">
            {juice.searching ? (
              <div className="empty-state" style={{ padding: 12 }}>
                <Loader2 size={16} className="spin" />
                <span>Searching Juice WRLD API...</span>
              </div>
            ) : juice.error ? (
              <div className="empty-state" style={{ padding: 10 }}>
                <span>{juice.error}</span>
              </div>
            ) : juice.searchResults.length === 0 ? (
              <div className="empty-state" style={{ padding: 12 }}>
                <span>No playable tracks found. Try another search or hit Radio.</span>
              </div>
            ) : (
              juice.searchResults.map((track) => {
                const isCurrent = juice.currentTrack?.id === track.id;
                return (
                  <button
                    key={track.id}
                    className={`juice-track-row ${isCurrent ? "active" : ""}`}
                    onClick={() => {
                      juice.playTrack(track, juice.searchResults);
                      setBrowsingJuice(false);
                      setAllowKeyboardInput(false).catch(() => {});
                    }}
                  >
                    <div className="juice-track-info">
                      <span className="juice-track-name truncate">{track.title}</span>
                      <span className="juice-track-sub truncate">
                        {track.category}
                        {track.era ? ` · ${track.era}` : ""}
                        {track.length ? ` · ${track.length}` : ""}
                        {track.hasSyncedLyrics ? " · Synced Lyrics" : ""}
                      </span>
                    </div>
                    <Play size={12} fill={isCurrent ? "currentColor" : "none"} />
                  </button>
                );
              })
            )}
          </div>
        </div>
      );
    }

    const track = juice.currentTrack;
    const pct =
      juice.duration > 0 ? Math.max(0, Math.min(100, (juice.currentTime / juice.duration) * 100)) : 0;

    return (
      <div className="media-panel">
        {sourceSwitcher}

        {!track ? (
          <div className="empty-state">
            <Radio size={24} opacity={0.55} color="#9B7BFF" />
            <div>Stream released & unreleased tracks from juicewrldapi.com</div>
            <div style={{ display: "flex", gap: 8, marginTop: 4 }}>
              <button
                className="action-primary"
                style={{ padding: "6px 12px", fontSize: 11.5 }}
                onClick={() => juice.playRandom().catch(() => {})}
              >
                {juice.isLoading ? <Loader2 size={12} className="spin" /> : <Radio size={12} />}
                Start Radio
              </button>
              <button
                className="action-secondary"
                style={{ padding: "6px 12px", fontSize: 11.5 }}
                onClick={() => {
                  setBrowsingJuice(true);
                  juice.runSearch("", juice.category).catch(() => {});
                }}
              >
                <Search size={12} />
                Browse Songs
              </button>
            </div>
            {juice.error && <div style={{ color: "#ff8c9b", fontSize: 11 }}>{juice.error}</div>}
          </div>
        ) : showLyrics && track.lyrics ? (
          <div className="lyrics-box">
            {syncedLines.length > 0 ? (
              <div className="lyrics-synced">
                {[-1, 0, 1].map((offset) => {
                  const idx = Math.max(0, activeLyricIdx) + offset;
                  const line = syncedLines[idx];
                  if (!line) return <div key={offset} className="lyric-line dim" />;
                  return (
                    <button
                      key={`${idx}-${line.timeSecs}`}
                      className={`lyric-line ${offset === 0 ? "active" : "dim"} truncate`}
                      onClick={() => juice.seek(line.timeSecs)}
                    >
                      {line.text}
                    </button>
                  );
                })}
              </div>
            ) : (
              <div className="lyrics-plain">{track.lyrics}</div>
            )}

            <div className="media-progress-row">
              <span className="time-label tabular">{formatDuration(juice.currentTime)}</span>
              <div className="progress-track" onClick={handleJuiceSeek}>
                <div className="progress-fill" style={{ width: `${pct}%` }} />
              </div>
              <span className="time-label right tabular">
                {juice.duration > 0 ? formatDuration(juice.duration) : track.length || "0:00"}
              </span>
            </div>
          </div>
        ) : (
          <>
            <div className="media-top">
              <div className="media-cover-wrap">
                {track.artworkUrl ? (
                  <>
                    {!reducedMotion && (
                      <img src={track.artworkUrl} alt="" className="media-cover-glow" aria-hidden="true" />
                    )}
                    <img src={track.artworkUrl} alt={track.title} className="media-cover" />
                  </>
                ) : (
                  <div className="media-cover-placeholder">
                    <Disc3 size={24} />
                  </div>
                )}
              </div>

              <AnimatePresence mode="wait">
                <motion.div
                  key={track.id}
                  className="media-meta"
                  initial={reducedMotion ? false : { opacity: 0, y: 4 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={reducedMotion ? undefined : { opacity: 0, y: -4 }}
                  transition={{ duration: 0.16 }}
                >
                  <div className="media-source">
                    <span>
                      {track.category}
                      {track.era ? ` · ${track.era}` : ""}
                    </span>
                    <AudioVisualizer
                      playing={juice.isPlaying}
                      reduced={reducedMotion}
                      spectrum={spectrum}
                      bars={8}
                    />
                  </div>
                  <div className="media-title truncate">{track.title}</div>
                  <div className="media-artist truncate">
                    {syncedLines.length > 0 && activeLyricIdx >= 0 && lyricsEnabled
                      ? syncedLines[activeLyricIdx].text
                      : `${track.artist}${track.album && track.album !== track.era ? ` · ${track.album}` : ""}`}
                  </div>
                </motion.div>
              </AnimatePresence>
            </div>

            <div className="media-progress-row">
              <span className="time-label tabular">{formatDuration(juice.currentTime)}</span>
              <div className="progress-track" onClick={handleJuiceSeek} role="slider" aria-label="Seek">
                <div className="progress-fill" style={{ width: `${pct}%` }} />
              </div>
              <span className="time-label right tabular">
                {juice.duration > 0 ? formatDuration(juice.duration) : track.length || "0:00"}
              </span>
            </div>

            <div className="media-controls-spread">
              <div className="volume-cluster">
                <button className="icon-btn" style={{ width: 24, height: 24 }} onClick={juice.toggleMute}>
                  {juice.muted || juice.volume === 0 ? <VolumeX size={13} /> : <Volume2 size={13} />}
                </button>
                <input
                  type="range"
                  className="mini-volume"
                  min={0}
                  max={1}
                  step={0.05}
                  value={juice.muted ? 0 : juice.volume}
                  onChange={(e) => juice.setVolume(Number(e.target.value))}
                  aria-label="Volume"
                />
              </div>

              <div className="media-controls">
                <button className="ctrl-btn" onClick={juice.previous} title="Previous track">
                  <SkipBack size={16} />
                </button>
                <button
                  className="ctrl-btn primary"
                  onClick={juice.togglePlay}
                  title={juice.isPlaying ? "Pause" : "Play"}
                >
                  {juice.isLoading ? (
                    <Loader2 size={17} className="spin" />
                  ) : juice.isPlaying ? (
                    <Pause size={17} fill="currentColor" />
                  ) : (
                    <Play size={17} fill="currentColor" />
                  )}
                </button>
                <button
                  className="ctrl-btn"
                  onClick={() => juice.next().catch(() => {})}
                  title="Next / Random track"
                >
                  <SkipForward size={16} />
                </button>
              </div>

              <div style={{ width: 76, textAlign: "right", fontSize: 10, color: "#9295A3" }}>
                {juice.error ? "Retry" : "999 Radio"}
              </div>
            </div>
          </>
        )}
      </div>
    );
  }

  const progressPct =
    media.durationSecs > 0
      ? Math.max(0, Math.min(100, (media.positionSecs / media.durationSecs) * 100))
      : 0;

  return (
    <div className="media-panel">
      {sourceSwitcher}

      {!media.hasSession ? (
        <div className="empty-state">
          <Disc3 size={24} opacity={0.45} />
          <div>No active Windows media session</div>
          <div style={{ display: "flex", gap: 8, marginTop: 4 }}>
            <button
              className="action-secondary"
              onClick={() => mediaRefresh().catch(() => {})}
              style={{ padding: "5px 10px", fontSize: 11 }}
            >
              <RefreshCw size={12} />
              Detect Media
            </button>
            {juiceEnabled && (
              <button
                className="action-primary"
                onClick={() => {
                  setSourceMode("juice");
                  juice.playRandom().catch(() => {});
                }}
                style={{ padding: "5px 10px", fontSize: 11 }}
              >
                <Radio size={12} />
                Juice WRLD Radio
              </button>
            )}
          </div>
        </div>
      ) : (
        <>
          <div className="media-top">
            <div className="media-cover-wrap">
              {media.artworkDataUrl ? (
                <>
                  {!reducedMotion && (
                    <img
                      src={media.artworkDataUrl}
                      alt=""
                      className="media-cover-glow"
                      aria-hidden="true"
                    />
                  )}
                  <img
                    src={media.artworkDataUrl}
                    alt={media.album || media.title}
                    className="media-cover"
                  />
                </>
              ) : (
                <div className="media-cover-placeholder">
                  <Disc3 size={24} />
                </div>
              )}
            </div>

            <AnimatePresence mode="wait">
              <motion.div
                key={`${media.title}-${media.artist}`}
                className="media-meta"
                initial={reducedMotion ? false : { opacity: 0, y: 4 }}
                animate={{ opacity: 1, y: 0 }}
                exit={reducedMotion ? undefined : { opacity: 0, y: -4 }}
                transition={{ duration: 0.18 }}
              >
                <div className="media-source">
                  <span>{media.sourceApp || "Now Playing"}</span>
                  <AudioVisualizer
                    playing={media.isPlaying}
                    reduced={reducedMotion}
                    spectrum={spectrum}
                    bars={8}
                  />
                </div>
                <div className="media-title truncate">{media.title || "Untitled Track"}</div>
                <div className="media-artist truncate">
                  {media.artist || media.album || "Unknown Artist"}
                </div>
              </motion.div>
            </AnimatePresence>
          </div>

          <div className="media-progress-row">
            <span className="time-label tabular">{formatDuration(media.positionSecs)}</span>
            <div
              className="progress-track"
              onClick={handleSystemSeek}
              role="slider"
              aria-label="Playback position"
            >
              <div className="progress-fill" style={{ width: `${progressPct}%` }} />
            </div>
            <span className="time-label right tabular">{formatDuration(media.durationSecs)}</span>
          </div>

          <div className="media-controls">
            <button
              className="ctrl-btn"
              onClick={() => mediaPrevious().catch(() => {})}
              disabled={!media.canPrevious}
              title="Previous track"
            >
              <SkipBack size={17} />
            </button>
            <button
              className="ctrl-btn primary"
              onClick={() => mediaPlayPause().catch(() => {})}
              disabled={!media.canPlayPause}
              title={media.isPlaying ? "Pause" : "Play"}
            >
              {media.isPlaying ? (
                <Pause size={18} fill="currentColor" />
              ) : (
                <Play size={18} fill="currentColor" />
              )}
            </button>
            <button
              className="ctrl-btn"
              onClick={() => mediaNext().catch(() => {})}
              disabled={!media.canNext}
              title="Next track"
            >
              <SkipForward size={17} />
            </button>
          </div>
        </>
      )}
    </div>
  );
}
