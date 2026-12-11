import { useEffect, useRef, useState } from "react";
import {
  Clipboard,
  Copy,
  Download,
  File,
  Folder,
  FolderOpen,
  NotebookPen,
  Trash2,
} from "lucide-react";
import {
  clearClipboardHistory,
  clearShelfFiles,
  copyClipboardItem,
  deleteClipboardItem,
  openPath,
  removeShelfFile,
  revealPath,
  saveQuickNotes,
  setAllowKeyboardInput,
} from "../../api/tauri";
import type {
  ClipboardEntry,
  DownloadSnapshot,
  ShelfFile,
} from "../../types/island";
import { formatThroughput } from "../../utils/format";

type ShelfSubTab = "files" | "clipboard" | "notes" | "downloads";

interface Props {
  shelfFiles: ShelfFile[];
  clipboardHistory: ClipboardEntry[];
  downloads: DownloadSnapshot;
  notes: string;
  setNotes: (val: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1_073_741_824) return `${(bytes / 1_073_741_824).toFixed(1)} GB`;
  if (bytes >= 1_048_576) return `${(bytes / 1_048_576).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

export function ShelfPanel({
  shelfFiles,
  clipboardHistory,
  downloads,
  notes,
  setNotes,
}: Props) {
  const [sub, setSub] = useState<ShelfSubTab>(
    downloads.active.length > 0 ? "downloads" : "files"
  );
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const saveTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
      setAllowKeyboardInput(false).catch(() => {});
    };
  }, []);

  const handleNotesChange = (val: string) => {
    setNotes(val);
    if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
    saveTimerRef.current = window.setTimeout(() => {
      saveQuickNotes(val).catch(() => {});
    }, 350);
  };

  return (
    <div className="shelf-panel">
      <div className="media-source-bar">
        <div className="mini-segmented">
          <button
            className={`mini-seg-btn ${sub === "files" ? "active" : ""}`}
            onClick={() => setSub("files")}
          >
            Shelf ({shelfFiles.length})
          </button>
          <button
            className={`mini-seg-btn ${sub === "clipboard" ? "active" : ""}`}
            onClick={() => setSub("clipboard")}
          >
            Clipboard ({clipboardHistory.length})
          </button>
          <button
            className={`mini-seg-btn ${sub === "notes" ? "active" : ""}`}
            onClick={() => setSub("notes")}
          >
            Notes
          </button>
          <button
            className={`mini-seg-btn ${sub === "downloads" ? "active" : ""}`}
            onClick={() => setSub("downloads")}
          >
            Downloads {downloads.active.length > 0 ? `(${downloads.active.length})` : ""}
          </button>
        </div>

        {sub === "files" && shelfFiles.length > 0 && (
          <button
            className="mini-action-btn"
            onClick={() => clearShelfFiles().catch(() => {})}
            title="Clear pinned files"
          >
            <Trash2 size={11} />
            Clear
          </button>
        )}
        {sub === "clipboard" && clipboardHistory.length > 0 && (
          <button
            className="mini-action-btn"
            onClick={() => clearClipboardHistory().catch(() => {})}
            title="Clear clipboard history"
          >
            <Trash2 size={11} />
            Clear
          </button>
        )}
      </div>

      {sub === "files" && (
        <div className="shelf-list">
          {shelfFiles.length === 0 ? (
            <div className="drop-hint-box">
              <FolderOpen size={20} opacity={0.55} />
              <div>Drag & drop any file onto Neon Island to pin it here</div>
            </div>
          ) : (
            shelfFiles.map((f) => (
              <div className="shelf-row" key={f.id}>
                <button
                  className="shelf-row-main"
                  onClick={() => openPath(f.path).catch(() => {})}
                  title={`Open ${f.path}`}
                >
                  {f.isDir ? <Folder size={13} color="#61DFFF" /> : <File size={13} color="#9B7BFF" />}
                  <span className="truncate">{f.name}</span>
                  {!f.isDir && <span className="shelf-meta tabular">{formatBytes(f.sizeBytes)}</span>}
                </button>
                <button
                  className="icon-btn"
                  style={{ width: 22, height: 22 }}
                  onClick={() => revealPath(f.path).catch(() => {})}
                  title="Reveal in Explorer"
                >
                  <FolderOpen size={11} />
                </button>
                <button
                  className="icon-btn"
                  style={{ width: 22, height: 22 }}
                  onClick={() => removeShelfFile(f.id).catch(() => {})}
                  title="Unpin"
                >
                  <Trash2 size={11} />
                </button>
              </div>
            ))
          )}
        </div>
      )}

      {sub === "clipboard" && (
        <div className="shelf-list">
          {clipboardHistory.length === 0 ? (
            <div className="drop-hint-box">
              <Clipboard size={19} opacity={0.5} />
              <div>Copy text anywhere — recent items appear here for 1-click reuse</div>
            </div>
          ) : (
            clipboardHistory.map((item) => (
              <div className="shelf-row" key={item.id}>
                <button
                  className="shelf-row-main"
                  onClick={() => {
                    copyClipboardItem(item.text).catch(() => {});
                    setCopiedId(item.id);
                    window.setTimeout(() => setCopiedId(null), 1200);
                  }}
                  title="Click to copy again"
                >
                  <Copy size={12} color={copiedId === item.id ? "#65E6AD" : "#9295A3"} />
                  <span className="truncate">
                    {copiedId === item.id ? "Copied!" : item.preview}
                  </span>
                </button>
                <button
                  className="icon-btn"
                  style={{ width: 22, height: 22 }}
                  onClick={() => deleteClipboardItem(item.id).catch(() => {})}
                  title="Remove"
                >
                  <Trash2 size={11} />
                </button>
              </div>
            ))
          )}
        </div>
      )}

      {sub === "notes" && (
        <div className="notes-wrap">
          <textarea
            className="notes-area"
            placeholder="Quick scratchpad (auto-saves locally)..."
            value={notes}
            onChange={(e) => handleNotesChange(e.target.value)}
            onFocus={() => setAllowKeyboardInput(true).catch(() => {})}
            onBlur={() => {
              setAllowKeyboardInput(false).catch(() => {});
              saveQuickNotes(notes).catch(() => {});
            }}
          />
          <div className="notes-foot">
            <NotebookPen size={11} />
            <span>Auto-saved to %APPDATA%\NeonIsland</span>
          </div>
        </div>
      )}

      {sub === "downloads" && (
        <div className="shelf-list">
          {downloads.active.length === 0 && downloads.recent.length === 0 ? (
            <div className="drop-hint-box">
              <Download size={19} opacity={0.5} />
              <div>Watching your Downloads folder for live browser downloads</div>
            </div>
          ) : (
            <>
              {downloads.active.map((dl) => (
                <div className="shelf-row active-dl" key={dl.id}>
                  <div className="shelf-row-main">
                    <Download size={13} color="#61DFFF" />
                    <span className="truncate">{dl.filename}</span>
                    <span className="shelf-meta tabular" style={{ color: "#61DFFF" }}>
                      {formatBytes(dl.bytesDownloaded)} · {formatThroughput(dl.speedKbps)}
                    </span>
                  </div>
                </div>
              ))}
              {downloads.recent.map((dl) => (
                <div className="shelf-row" key={dl.path}>
                  <button
                    className="shelf-row-main"
                    onClick={() => openPath(dl.path).catch(() => {})}
                  >
                    <Download size={12} color="#65E6AD" />
                    <span className="truncate">{dl.filename}</span>
                    <span className="shelf-meta tabular">{formatBytes(dl.sizeBytes)}</span>
                  </button>
                  <button
                    className="icon-btn"
                    style={{ width: 22, height: 22 }}
                    onClick={() => revealPath(dl.path).catch(() => {})}
                    title="Show in folder"
                  >
                    <FolderOpen size={11} />
                  </button>
                </div>
              ))}
            </>
          )}
        </div>
      )}
    </div>
  );
}
