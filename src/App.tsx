import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { i18n } from "./i18n";
import "./App.css";

type MatchModeArg = "domains" | "regex";

type ExtractionSummary = {
  filesProcessed: number;
  filesTotalTxt: number;
  totalMatches: number;
  perDomain: Record<string, number>;
  resultsDir: string;
  log: string[];
  cancelled: boolean;
  durationMs: number;
  linesRead: number;
  bytesRead: number;
  linesPerSec: number;
};

type DedupeSummary = {
  filesProcessed: number;
  linesRemoved: number;
};

type UiSettings = {
  folder: string;
  domains: string;
  strictDomain: boolean;
  stripWww: boolean;
  dedupeLines: boolean;
  fileExtensions: string;
  matchMode: string;
  language: string;
};

function parseExtensions(csv: string): string[] {
  const parts = csv.split(/[,;\s]+/);
  const out: string[] = [];
  for (const p of parts) {
    const t = p.trim().replace(/^\./, "");
    if (t) out.push(t);
  }
  return out.length ? out : ["txt"];
}

function formatNum(n: number): string {
  if (!Number.isFinite(n)) return "0";
  return n >= 10 ? n.toFixed(0) : n.toFixed(1);
}

function App() {
  const { t } = useTranslation();
  const [folderPath, setFolderPath] = useState("");
  const [domains, setDomains] = useState("");
  const [scanInProgress, setScanInProgress] = useState(false);
  const [dedupeInProgress, setDedupeInProgress] = useState(false);
  const busy = scanInProgress || dedupeInProgress;
  const [logLines, setLogLines] = useState<string[]>([]);
  const [summary, setSummary] = useState<ExtractionSummary | null>(null);
  const [dedupeSummary, setDedupeSummary] = useState<DedupeSummary | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [strictDomain, setStrictDomain] = useState(true);
  const [stripWww, setStripWww] = useState(true);
  const [dedupeLines, setDedupeLines] = useState(false);
  const [fileExtensionsCsv, setFileExtensionsCsv] = useState("txt");
  const [matchModeUi, setMatchModeUi] = useState<MatchModeArg>("domains");
  const [language, setLanguage] = useState("en");

  const [hydrated, setHydrated] = useState(false);
  const [dropHighlight, setDropHighlight] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [appVersion, setAppVersion] = useState("");
  const [updateBusy, setUpdateBusy] = useState(false);
  const [updateNote, setUpdateNote] = useState<string | null>(null);

  const isProd = import.meta.env.PROD;

  useEffect(() => {
    invoke<string>("app_version").then(setAppVersion).catch(() => setAppVersion("?"));
  }, []);

  useEffect(() => {
    invoke<UiSettings>("load_settings")
      .then((s) => {
        setFolderPath(s.folder ?? "");
        setDomains(s.domains ?? "");
        setStrictDomain(s.strictDomain ?? true);
        setStripWww(s.stripWww ?? true);
        setDedupeLines(s.dedupeLines ?? false);
        setFileExtensionsCsv(s.fileExtensions ?? "txt");
        const mm = s.matchMode === "regex" ? "regex" : "domains";
        setMatchModeUi(mm);
        const lng = s.language === "ar" ? "ar" : "en";
        setLanguage(lng);
        void i18n.changeLanguage(lng);
        setHydrated(true);
      })
      .catch(() => setHydrated(true));
  }, []);

  useEffect(() => {
    if (!hydrated) return;
    const id = window.setTimeout(() => {
      invoke("save_settings", {
        settings: {
          folder: folderPath,
          domains,
          strictDomain,
          stripWww,
          dedupeLines,
          fileExtensions: fileExtensionsCsv,
          matchMode: matchModeUi,
          language,
        },
      }).catch(() => {});
    }, 500);
    return () => clearTimeout(id);
  }, [
    hydrated,
    folderPath,
    domains,
    strictDomain,
    stripWww,
    dedupeLines,
    fileExtensionsCsv,
    matchModeUi,
    language,
  ]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<string>("extract-progress", (event) => {
      setLogLines((prev) => [...prev, event.payload].slice(-800));
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter") setDropHighlight(true);
        if (p.type === "leave") setDropHighlight(false);
        if (p.type === "drop") {
          setDropHighlight(false);
          if (p.paths.length === 0) return;
          invoke<string>("normalize_drop_path", { path: p.paths[0] })
            .then((path) => {
              setFolderPath(path);
              setError(null);
            })
            .catch((e) => setError(String(e)));
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      unlisten?.();
    };
  }, []);

  const canStart = useMemo(() => {
    if (!folderPath.trim() || busy) return false;
    if (matchModeUi === "domains") return domains.trim().length > 0;
    return domains.split("\n").some((l) => l.trim().length > 0);
  }, [folderPath, domains, busy, matchModeUi]);

  const pickFolder = useCallback(async () => {
    setError(null);
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("selectFolderTitle"),
      recursive: true,
    });
    if (typeof selected === "string") {
      setFolderPath(selected);
    }
  }, [t]);

  const runExtraction = useCallback(async () => {
    setError(null);
    setSummary(null);
    setDedupeSummary(null);
    setLogLines([]);
    setScanInProgress(true);
    try {
      const result = await invoke<ExtractionSummary>("run_extraction", {
        folder: folderPath.trim(),
        domains: domains.trim(),
        options: {
          strictDomain,
          stripWww,
          dedupeLines,
          fileExtensions: parseExtensions(fileExtensionsCsv),
          matchMode: matchModeUi,
        },
      });
      setSummary(result);
      setLogLines(result.log);
    } catch (e) {
      setError(String(e));
    } finally {
      setScanInProgress(false);
    }
  }, [folderPath, domains, strictDomain, stripWww, dedupeLines, fileExtensionsCsv, matchModeUi]);

  const stopScan = useCallback(async () => {
    try {
      await invoke("cancel_scan");
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const runDedupe = useCallback(async () => {
    setError(null);
    setDedupeSummary(null);
    setDedupeInProgress(true);
    try {
      const result = await invoke<DedupeSummary>("dedupe_results", {
        folder: folderPath.trim(),
      });
      setDedupeSummary(result);
    } catch (e) {
      setError(String(e));
    } finally {
      setDedupeInProgress(false);
    }
  }, [folderPath]);

  const openResults = useCallback(async () => {
    const dir = summary?.resultsDir;
    if (!dir) return;
    try {
      await openPath(dir);
    } catch (e) {
      setError(String(e));
    }
  }, [summary?.resultsDir]);

  const copySummaryJson = useCallback(async () => {
    if (!summary) return;
    try {
      await navigator.clipboard.writeText(JSON.stringify(summary, null, 2));
    } catch (e) {
      setError(String(e));
    }
  }, [summary]);

  const checkForUpdates = useCallback(async () => {
    setUpdateNote(null);
    setUpdateBusy(true);
    setError(null);
    try {
      const update = await check();
      if (!update) {
        setUpdateNote(t("updateNone"));
        return;
      }
      setUpdateNote(t("updateAvailable", { version: update.version }));
      await update.downloadAndInstall();
      setUpdateNote(t("updateInstalling"));
      await relaunch();
    } catch (e) {
      setError(`${t("updateError")}: ${String(e)}`);
    } finally {
      setUpdateBusy(false);
    }
  }, [t]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (aboutOpen) {
          setAboutOpen(false);
          return;
        }
        if (scanInProgress) void stopScan();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
        e.preventDefault();
        if (
          folderPath.trim().length > 0 &&
          (matchModeUi === "domains" ? domains.trim().length > 0 : domains.split("\n").some((l) => l.trim())) &&
          !scanInProgress &&
          !dedupeInProgress
        ) {
          void runExtraction();
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    aboutOpen,
    scanInProgress,
    dedupeInProgress,
    folderPath,
    domains,
    matchModeUi,
    stopScan,
    runExtraction,
  ]);

  const exportSummaryJson = useCallback(async () => {
    if (!summary) return;
    try {
      const path = await save({
        filters: [{ name: t("dialogJson"), extensions: ["json"] }],
        defaultPath: "ulp-summary.json",
        title: t("exportSummaryTitle"),
      });
      if (path === null) return;
      await invoke("write_text_file", {
        path,
        contents: JSON.stringify(summary, null, 2),
      });
    } catch (e) {
      setError(String(e));
    }
  }, [summary, t]);

  const onLanguageChange = (lng: string) => {
    const next = lng === "ar" ? "ar" : "en";
    setLanguage(next);
    void i18n.changeLanguage(next);
  };

  return (
    <div className={`app${dropHighlight ? " drop-active" : ""}`}>
      <header className="header">
        <div className="header-inner">
          <div className="header-row">
            <h1 className="title">{t("appTitle")}</h1>
            <div className="header-actions">
              <label className="lang-label">
                <select
                  className="select"
                  value={language}
                  onChange={(e) => onLanguageChange(e.target.value)}
                  disabled={busy}
                  aria-label={t("language")}
                >
                  <option value="en">{t("langEn")}</option>
                  <option value="ar">{t("langAr")}</option>
                </select>
              </label>
              <button type="button" className="btn btn-tiny ghost" onClick={() => setAboutOpen(true)}>
                {t("about")}
              </button>
            </div>
          </div>
          <p className="subtitle">{t("subtitle")}</p>
        </div>
      </header>

      <main className="main">
        <div className="main-workspace">
          <div className="main-col main-col--form">
        <section className="panel panel-form">
          <label className="label" htmlFor="folder">
            {t("folderPath")}
          </label>
          <div className="field-row">
            <input
              id="folder"
              type="text"
              placeholder={t("folderPlaceholder")}
              value={folderPath}
              onChange={(e) => setFolderPath(e.target.value)}
              disabled={busy}
              className="input input-grow"
              spellCheck={false}
            />
            <button type="button" className="btn secondary" onClick={pickFolder} disabled={busy}>
              {t("browse")}
            </button>
          </div>

          <fieldset className="match-mode-fieldset mt">
            <legend className="label">{t("matchMode")}</legend>
            <div className="radio-row">
              <label className="check">
                <input
                  type="radio"
                  name="matchMode"
                  checked={matchModeUi === "domains"}
                  onChange={() => setMatchModeUi("domains")}
                  disabled={busy}
                />
                <span>{t("modeDomains")}</span>
              </label>
              <label className="check">
                <input
                  type="radio"
                  name="matchMode"
                  checked={matchModeUi === "regex"}
                  onChange={() => setMatchModeUi("regex")}
                  disabled={busy}
                />
                <span>{t("modeRegex")}</span>
              </label>
            </div>
          </fieldset>

          <label className="label mt" htmlFor="domains">
            {matchModeUi === "domains" ? t("matchQueryLabel") : t("matchQueryLabelRegex")}
          </label>
          {matchModeUi === "domains" ? (
            <input
              id="domains"
              type="text"
              placeholder={t("matchQueryPlaceholderDomains")}
              value={domains}
              onChange={(e) => setDomains(e.target.value)}
              disabled={busy}
              className="input"
            />
          ) : (
            <textarea
              id="domains"
              rows={4}
              placeholder={t("matchQueryPlaceholderRegex")}
              value={domains}
              onChange={(e) => setDomains(e.target.value)}
              disabled={busy}
              className="input textarea"
              spellCheck={false}
            />
          )}

          <p className="hints subtle-hint">
            {matchModeUi === "domains" ? t("helpStrictDomains") : t("helpRegex")}
          </p>

          <label className="label mt" htmlFor="exts">
            {t("fileExtensions")}
          </label>
          <input
            id="exts"
            type="text"
            placeholder="txt, log, md"
            value={fileExtensionsCsv}
            onChange={(e) => setFileExtensionsCsv(e.target.value)}
            disabled={busy}
            className="input"
            spellCheck={false}
          />
          <p className="hints subtle-hint">{t("fileExtensionsHint")}</p>

          <div className="options mt">
            <label className="check">
              <input
                type="checkbox"
                checked={strictDomain}
                onChange={(e) => setStrictDomain(e.target.checked)}
                disabled={busy || matchModeUi === "regex"}
              />
              <span>{t("strictDomain")}</span>
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={stripWww}
                onChange={(e) => setStripWww(e.target.checked)}
                disabled={busy || matchModeUi === "regex"}
              />
              <span>{t("stripWww")}</span>
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={dedupeLines}
                onChange={(e) => setDedupeLines(e.target.checked)}
                disabled={busy}
              />
              <span>{t("dedupeLines")}</span>
            </label>
          </div>

          <p className="hints">{t("hintsShortcuts")}</p>

          <div className="actions">
            <button type="button" className="btn primary" disabled={!canStart} onClick={runExtraction}>
              {scanInProgress ? t("scanning") : t("startScan")}
            </button>
            <button type="button" className="btn warn" disabled={!scanInProgress} onClick={stopScan}>
              {t("stop")}
            </button>
            <button
              type="button"
              className="btn ghost"
              disabled={!summary?.resultsDir || busy}
              onClick={openResults}
            >
              {t("openResults")}
            </button>
            <button
              type="button"
              className="btn secondary"
              disabled={busy || folderPath.trim().length === 0}
              onClick={runDedupe}
              title={t("duplicateCleanerTitle")}
            >
              {dedupeInProgress ? t("cleaning") : t("duplicateCleaner")}
            </button>
          </div>

          <div className="actions secondary-actions">
            <button
              type="button"
              className="btn ghost"
              disabled={!summary || busy}
              onClick={copySummaryJson}
            >
              {t("copySummary")}
            </button>
            <button
              type="button"
              className="btn ghost"
              disabled={!summary || busy}
              onClick={exportSummaryJson}
            >
              {t("exportSummary")}
            </button>
          </div>
        </section>
          </div>

          <div className="main-col main-col--output">
        {error && (
          <div className="banner error" role="alert">
            {error}
          </div>
        )}

        {dedupeSummary && (
          <div className="banner ok" role="status">
            {t("dedupeBanner", {
              files: dedupeSummary.filesProcessed,
              removed: dedupeSummary.linesRemoved,
            })}
          </div>
        )}

        <section className="panel log-panel">
          <div className="log-header">
            <span className="label">{t("log")}</span>
            {summary && (
              <div className="log-badges">
                <span className="badge">
                  {t("summaryLine", {
                    cancelled: summary.cancelled ? t("stopped") : "",
                    matches: summary.totalMatches,
                    processed: summary.filesProcessed,
                    total: summary.filesTotalTxt,
                  })}
                </span>
                <span className="badge badge-dim">
                  {t("perfBadge", {
                    duration: summary.durationMs,
                    lines: summary.linesRead.toLocaleString(),
                    bytes: summary.bytesRead.toLocaleString(),
                    lps: formatNum(summary.linesPerSec),
                  })}
                </span>
              </div>
            )}
          </div>
          <pre className="log">{logLines.length ? logLines.join("\n") : scanInProgress ? "…" : "—"}</pre>
        </section>

        {summary && Object.keys(summary.perDomain).length > 0 && (
          <section className="panel summary">
            <span className="label">{t("perDomain")}</span>
            <ul className="domain-list">
              {Object.entries(summary.perDomain).map(([d, n]) => (
                <li key={d}>
                  <span className="domain-name">{d}</span>
                  <span className="domain-count">{n}</span>
                </li>
              ))}
            </ul>
          </section>
        )}
          </div>
        </div>
      </main>

      <footer className="footer">
        <span>{t("footerSettings")}</span> <code>{t("footerMatches")}</code>
      </footer>

      {aboutOpen && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={() => setAboutOpen(false)}
        >
          <div className="modal" role="dialog" aria-labelledby="about-title" onClick={(e) => e.stopPropagation()}>
            <h2 id="about-title">{t("appTitle")}</h2>
            <p className="modal-version">
              {t("version")} {appVersion}
            </p>
            <p className="modal-blurb">{t("modalBlurb")}</p>
            {isProd && (
              <div className="modal-updater">
                <button
                  type="button"
                  className="btn secondary"
                  disabled={updateBusy}
                  onClick={() => void checkForUpdates()}
                >
                  {updateBusy ? t("updateChecking") : t("checkUpdates")}
                </button>
                {updateNote && <p className="modal-update-note">{updateNote}</p>}
              </div>
            )}
            <button type="button" className="btn primary modal-close" onClick={() => setAboutOpen(false)}>
              {t("close")}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
