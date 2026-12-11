import { useCallback, useEffect, useRef, useState } from "react";
import { juiceRandomSong, juiceSearchSongs } from "../api/tauri";
import type { JuiceTrack } from "../types/island";

export interface JuicePlayerController {
  currentTrack: JuiceTrack | null;
  isPlaying: boolean;
  isLoading: boolean;
  error: string | null;
  currentTime: number;
  duration: number;
  volume: number;
  muted: boolean;
  query: string;
  setQuery: (q: string) => void;
  category: string;
  setCategory: (cat: string) => void;
  searchResults: JuiceTrack[];
  searching: boolean;
  hasPrevious: boolean;
  playTrack: (track: JuiceTrack, queueSource?: JuiceTrack[]) => void;
  playRandom: () => Promise<void>;
  togglePlay: () => void;
  next: () => Promise<void>;
  previous: () => void;
  seek: (secs: number) => void;
  setVolume: (v: number) => void;
  toggleMute: () => void;
  runSearch: (overrideQuery?: string, overrideCategory?: string) => Promise<void>;
}

export function useJuicePlayer(): JuicePlayerController {
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const queueRef = useRef<JuiceTrack[]>([]);
  const historyRef = useRef<JuiceTrack[]>([]);
  const currentRef = useRef<JuiceTrack | null>(null);

  const [currentTrack, setCurrentTrack] = useState<JuiceTrack | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [volume, setVolumeState] = useState(0.8);
  const [muted, setMuted] = useState(false);

  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("all");
  const [searchResults, setSearchResults] = useState<JuiceTrack[]>([]);
  const [searching, setSearching] = useState(false);
  const [historyLen, setHistoryLen] = useState(0);

  const loadAndPlay = useCallback((track: JuiceTrack, pushHistory: boolean) => {
    const audio = audioRef.current;
    if (!audio) return;

    if (pushHistory && currentRef.current && currentRef.current.id !== track.id) {
      historyRef.current = [currentRef.current, ...historyRef.current].slice(0, 30);
      setHistoryLen(historyRef.current.length);
    }

    currentRef.current = track;
    setCurrentTrack(track);
    setError(null);
    setIsLoading(true);
    setCurrentTime(0);
    setDuration(0);

    audio.src = track.streamUrl;
    audio.load();
    audio
      .play()
      .then(() => {
        setIsPlaying(true);
        setIsLoading(false);
      })
      .catch((err) => {
        setIsPlaying(false);
        setIsLoading(false);
        setError(err?.message || "Playback blocked or stream failed");
      });
  }, []);

  const playRandom = useCallback(async () => {
    setIsLoading(true);
    setError(null);
    try {
      const track = await juiceRandomSong();
      loadAndPlay(track, true);
    } catch (err) {
      setIsLoading(false);
      setError(String(err));
    }
  }, [loadAndPlay]);

  const next = useCallback(async () => {
    const q = queueRef.current;
    const cur = currentRef.current;
    if (q.length > 0 && cur) {
      const idx = q.findIndex((t) => t.id === cur.id);
      if (idx >= 0 && idx + 1 < q.length) {
        loadAndPlay(q[idx + 1], true);
        return;
      }
    }
    await playRandom();
  }, [loadAndPlay, playRandom]);

  const nextRef = useRef(next);
  nextRef.current = next;

  useEffect(() => {
    const audio = new Audio();
    audio.preload = "metadata";
    audio.crossOrigin = "anonymous";
    audio.volume = 0.8;
    audioRef.current = audio;

    const onTimeUpdate = () => setCurrentTime(audio.currentTime || 0);
    const onLoadedMetadata = () => {
      setDuration(Number.isFinite(audio.duration) ? audio.duration : 0);
      setIsLoading(false);
    };
    const onPlay = () => {
      setIsPlaying(true);
      setIsLoading(false);
    };
    const onPause = () => setIsPlaying(false);
    const onWaiting = () => setIsLoading(true);
    const onCanPlay = () => setIsLoading(false);
    const onEnded = () => {
      setIsPlaying(false);
      nextRef.current().catch(() => {});
    };
    const onError = () => {
      setIsPlaying(false);
      setIsLoading(false);
      setError("Could not stream this track — try Next or Radio");
    };

    audio.addEventListener("timeupdate", onTimeUpdate);
    audio.addEventListener("loadedmetadata", onLoadedMetadata);
    audio.addEventListener("play", onPlay);
    audio.addEventListener("pause", onPause);
    audio.addEventListener("waiting", onWaiting);
    audio.addEventListener("canplay", onCanPlay);
    audio.addEventListener("ended", onEnded);
    audio.addEventListener("error", onError);

    return () => {
      audio.pause();
      audio.src = "";
      audio.removeEventListener("timeupdate", onTimeUpdate);
      audio.removeEventListener("loadedmetadata", onLoadedMetadata);
      audio.removeEventListener("play", onPlay);
      audio.removeEventListener("pause", onPause);
      audio.removeEventListener("waiting", onWaiting);
      audio.removeEventListener("canplay", onCanPlay);
      audio.removeEventListener("ended", onEnded);
      audio.removeEventListener("error", onError);
    };
  }, []);

  const playTrack = useCallback(
    (track: JuiceTrack, queueSource?: JuiceTrack[]) => {
      if (queueSource) {
        queueRef.current = queueSource;
      }
      loadAndPlay(track, true);
    },
    [loadAndPlay]
  );

  const togglePlay = useCallback(() => {
    const audio = audioRef.current;
    if (!audio) return;
    if (!currentRef.current) {
      playRandom().catch(() => {});
      return;
    }
    if (audio.paused) {
      audio.play().catch((err) => setError(err?.message || "Playback failed"));
    } else {
      audio.pause();
    }
  }, [playRandom]);

  const previous = useCallback(() => {
    const audio = audioRef.current;
    if (audio && audio.currentTime > 3) {
      audio.currentTime = 0;
      setCurrentTime(0);
      return;
    }
    const prev = historyRef.current.shift();
    setHistoryLen(historyRef.current.length);
    if (prev) {
      loadAndPlay(prev, false);
    }
  }, [loadAndPlay]);

  const seek = useCallback((secs: number) => {
    const audio = audioRef.current;
    if (!audio || !Number.isFinite(audio.duration) || audio.duration <= 0) return;
    const clamped = Math.max(0, Math.min(audio.duration, secs));
    audio.currentTime = clamped;
    setCurrentTime(clamped);
  }, []);

  const setVolume = useCallback((v: number) => {
    const clamped = Math.max(0, Math.min(1, v));
    setVolumeState(clamped);
    if (audioRef.current) {
      audioRef.current.volume = clamped;
      if (clamped > 0 && audioRef.current.muted) {
        audioRef.current.muted = false;
        setMuted(false);
      }
    }
  }, []);

  const toggleMute = useCallback(() => {
    if (!audioRef.current) return;
    const nextMuted = !audioRef.current.muted;
    audioRef.current.muted = nextMuted;
    setMuted(nextMuted);
  }, []);

  const runSearch = useCallback(
    async (overrideQuery?: string, overrideCategory?: string) => {
      const q = overrideQuery ?? query;
      const cat = overrideCategory ?? category;
      setSearching(true);
      setError(null);
      try {
        const res = await juiceSearchSongs(q, cat === "all" ? undefined : cat, 1);
        setSearchResults(res.tracks);
        queueRef.current = res.tracks;
      } catch (err) {
        setError(String(err));
      } finally {
        setSearching(false);
      }
    },
    [query, category]
  );

  return {
    currentTrack,
    isPlaying,
    isLoading,
    error,
    currentTime,
    duration,
    volume,
    muted,
    query,
    setQuery,
    category,
    setCategory,
    searchResults,
    searching,
    hasPrevious: historyLen > 0,
    playTrack,
    playRandom,
    togglePlay,
    next,
    previous,
    seek,
    setVolume,
    toggleMute,
    runSearch,
  };
}
