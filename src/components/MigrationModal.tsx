import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t, useI18n } from "../i18n";

interface PreviewGroup {
  name: string;
  description: string;
  variable_count: number;
  hosts_count: number;
  exists: boolean;
}

interface Preview {
  version: number;
  groups: PreviewGroup[];
}

interface ImportResult {
  imported: number;
  skipped: number;
  overwritten: number;
  renamed: { from: string; to: string }[];
  failed: { name: string; reason: string }[];
}

type Mode = "skip" | "overwrite" | "rename";

interface Props {
  onClose: () => void;
  onImported: () => void;
}

const MODES: { value: Mode; labelKey: "import_mode_skip" | "import_mode_overwrite" | "import_mode_rename"; hintKey: "import_mode_skip_hint" | "import_mode_overwrite_hint" | "import_mode_rename_hint" }[] = [
  { value: "skip", labelKey: "import_mode_skip", hintKey: "import_mode_skip_hint" },
  { value: "overwrite", labelKey: "import_mode_overwrite", hintKey: "import_mode_overwrite_hint" },
  { value: "rename", labelKey: "import_mode_rename", hintKey: "import_mode_rename_hint" },
];

export function MigrationModal({ onClose, onImported }: Props) {
  const { messages } = useI18n();
  const [tab, setTab] = useState<"import" | "export">("import");
  const [jsonText, setJsonText] = useState("");
  const [mode, setMode] = useState<Mode>("skip");
  const [preview, setPreview] = useState<Preview | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [result, setResult] = useState<ImportResult | null>(null);
  const [exportJson, setExportJson] = useState("");
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  // The file is read in the webview, so the import works identically on every
  // platform without a native file-dialog plugin.
  const handleFile = useCallback((file: File) => {
    const reader = new FileReader();
    reader.onload = () => {
      setJsonText(String(reader.result ?? ""));
      setPreview(null);
      setResult(null);
      setError(null);
    };
    reader.onerror = () => setError(String(reader.error));
    reader.readAsText(file, "utf-8");
  }, []);

  const handlePreview = useCallback(async () => {
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      const data = await invoke<Preview>("preview_import", { jsonData: jsonText });
      setPreview(data);
      setSelected(new Set(data.groups.map((g) => g.name)));
    } catch (e) {
      setError(String(e));
      setPreview(null);
    } finally {
      setBusy(false);
    }
  }, [jsonText]);

  const handleImport = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const data = await invoke<ImportResult>("import_config", {
        jsonData: jsonText,
        mode,
        groups: Array.from(selected),
      });
      setResult(data);
      onImported();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, [jsonText, mode, selected, onImported]);

  const loadExport = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      setExportJson(await invoke<string>("export_config", { groups: null }));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    if (tab === "export" && !exportJson) loadExport();
  }, [tab, exportJson, loadExport]);

  const toggle = useCallback((name: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  }, []);

  const copyExport = useCallback(async () => {
    try {
      await navigator.clipboard.writeText(exportJson);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (e) {
      setError(String(e));
    }
  }, [exportJson]);

  const tabClass = (active: boolean) =>
    `px-4 py-2 text-sm font-medium rounded-lg transition-colors ${
      active
        ? "bg-indigo-500 text-white shadow-sm"
        : "text-slate-600 dark:text-gray-400 hover:bg-slate-100 dark:hover:bg-gray-700"
    }`;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      <div className="absolute inset-0 bg-black/30 backdrop-blur-sm" onClick={onClose} />
      <div className="relative bg-white dark:bg-gray-800 rounded-2xl shadow-2xl w-full max-w-2xl mx-4 overflow-hidden max-h-[90vh] flex flex-col">
        <div className="px-6 py-5 border-b border-slate-100 dark:border-gray-700 flex items-center justify-between">
          <h3 className="text-lg font-bold text-slate-800 dark:text-white">{messages.import_export}</h3>
          <div className="flex gap-1">
            <button className={tabClass(tab === "import")} onClick={() => setTab("import")}>
              {messages.import_config}
            </button>
            <button className={tabClass(tab === "export")} onClick={() => setTab("export")}>
              {messages.export_config}
            </button>
          </div>
        </div>

        <div className="p-6 space-y-4 overflow-y-auto scrollbar-thin">
          {error && (
            <div className="px-3 py-2 rounded-lg bg-red-50 dark:bg-red-500/10 text-red-600 dark:text-red-400 text-xs break-words">
              {error}
            </div>
          )}

          {tab === "import" ? (
            <>
              <div>
                <label className="block text-sm font-medium text-slate-700 dark:text-gray-300 mb-1.5">
                  {messages.import_source}
                  <span className="text-slate-300 dark:text-gray-500 font-normal ml-1">
                    ({messages.import_source_hint})
                  </span>
                </label>
                <div className="flex gap-2 mb-2">
                  <input
                    ref={fileInput}
                    type="file"
                    accept=".json,application/json"
                    className="hidden"
                    onChange={(e) => {
                      const file = e.target.files?.[0];
                      if (file) handleFile(file);
                    }}
                  />
                  <button
                    type="button"
                    onClick={() => fileInput.current?.click()}
                    className="px-3 py-2 text-sm rounded-lg border border-slate-200 dark:border-gray-600 text-slate-600 dark:text-gray-300 hover:bg-slate-50 dark:hover:bg-gray-700 transition-colors"
                  >
                    {messages.import_choose_file}
                  </button>
                  <button
                    type="button"
                    onClick={handlePreview}
                    disabled={busy || !jsonText.trim()}
                    className="px-3 py-2 text-sm rounded-lg bg-slate-100 dark:bg-gray-700 text-slate-700 dark:text-gray-200 hover:bg-slate-200 dark:hover:bg-gray-600 disabled:opacity-50 transition-colors"
                  >
                    {messages.import_preview}
                  </button>
                </div>
                <textarea
                  value={jsonText}
                  onChange={(e) => {
                    setJsonText(e.target.value);
                    setPreview(null);
                    setResult(null);
                  }}
                  placeholder={messages.import_paste_placeholder}
                  spellCheck={false}
                  className="w-full h-28 px-3 py-2 border border-slate-200 dark:border-gray-600 bg-white dark:bg-gray-700 rounded-xl text-xs font-mono text-slate-800 dark:text-gray-200 placeholder:text-slate-300 dark:placeholder:text-gray-500 focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-400"
                />
              </div>

              <div>
                <label className="block text-sm font-medium text-slate-700 dark:text-gray-300 mb-1.5">
                  {messages.import_mode}
                </label>
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                  {MODES.map((m) => (
                    <button
                      key={m.value}
                      type="button"
                      onClick={() => setMode(m.value)}
                      className={`text-left px-3 py-2 rounded-xl border transition-colors ${
                        mode === m.value
                          ? "border-indigo-400 bg-indigo-50 dark:bg-indigo-500/10"
                          : "border-slate-200 dark:border-gray-600 hover:bg-slate-50 dark:hover:bg-gray-700"
                      }`}
                    >
                      <div className="text-sm font-medium text-slate-800 dark:text-gray-200">
                        {messages[m.labelKey]}
                      </div>
                      <div className="text-xs text-slate-400 dark:text-gray-500 mt-0.5">{messages[m.hintKey]}</div>
                    </button>
                  ))}
                </div>
              </div>

              {preview && (
                <div>
                  <div className="flex items-center justify-between mb-1.5">
                    <label className="text-sm font-medium text-slate-700 dark:text-gray-300">
                      {messages.import_environments} ({selected.size}/{preview.groups.length})
                    </label>
                    <div className="flex gap-2 text-xs">
                      <button
                        type="button"
                        className="text-indigo-500 hover:text-indigo-600"
                        onClick={() => setSelected(new Set(preview.groups.map((g) => g.name)))}
                      >
                        {messages.import_select_all}
                      </button>
                      <button
                        type="button"
                        className="text-slate-400 hover:text-slate-500"
                        onClick={() => setSelected(new Set())}
                      >
                        {messages.import_select_none}
                      </button>
                    </div>
                  </div>
                  <div className="border border-slate-200 dark:border-gray-600 rounded-xl divide-y divide-slate-100 dark:divide-gray-700 max-h-52 overflow-y-auto scrollbar-thin">
                    {preview.groups.map((g) => (
                      <label
                        key={g.name}
                        className="flex items-center gap-3 px-3 py-2 cursor-pointer hover:bg-slate-50 dark:hover:bg-gray-700"
                      >
                        <input
                          type="checkbox"
                          checked={selected.has(g.name)}
                          onChange={() => toggle(g.name)}
                          className="rounded border-slate-300 text-indigo-500 focus:ring-indigo-400"
                        />
                        <span className="flex-1 min-w-0">
                          <span className="text-sm text-slate-800 dark:text-gray-200 truncate block">{g.name}</span>
                          <span className="text-xs text-slate-400 dark:text-gray-500">
                            {t(messages.vars_count, { n: g.variable_count })} · {t(messages.hosts_count, { n: g.hosts_count })}
                          </span>
                        </span>
                        {g.exists && (
                          <span className="text-xs px-2 py-0.5 rounded-full bg-amber-50 dark:bg-amber-500/10 text-amber-600 dark:text-amber-400">
                            {messages.import_exists}
                          </span>
                        )}
                      </label>
                    ))}
                  </div>
                </div>
              )}

              {result && (
                <div className="px-3 py-2 rounded-lg bg-emerald-50 dark:bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 text-xs space-y-1">
                  <div>
                    {t(messages.import_result, {
                      imported: result.imported,
                      overwritten: result.overwritten,
                      skipped: result.skipped,
                      renamed: result.renamed.length,
                      failed: result.failed.length,
                    })}
                  </div>
                  {result.renamed.map((r) => (
                    <div key={r.to}>
                      {messages.import_renamed}: {r.from} → {r.to}
                    </div>
                  ))}
                  {result.failed.map((f) => (
                    <div key={f.name} className="text-red-600 dark:text-red-400">
                      {messages.import_failed}: {f.name} — {f.reason}
                    </div>
                  ))}
                </div>
              )}
            </>
          ) : (
            <>
              <p className="text-xs text-slate-400 dark:text-gray-500">{messages.export_hint}</p>
              <textarea
                readOnly
                value={exportJson}
                spellCheck={false}
                className="w-full h-64 px-3 py-2 border border-slate-200 dark:border-gray-600 bg-slate-50 dark:bg-gray-900 rounded-xl text-xs font-mono text-slate-700 dark:text-gray-300"
              />
            </>
          )}
        </div>

        <div className="px-6 py-4 border-t border-slate-100 dark:border-gray-700 flex justify-end gap-3">
          {tab === "import" ? (
            <>
              <button
                type="button"
                onClick={onClose}
                className="px-4 py-2 text-sm text-slate-600 dark:text-gray-400 hover:bg-slate-50 dark:hover:bg-gray-700 rounded-lg transition-colors"
              >
                {messages.import_close}
              </button>
              <button
                type="button"
                onClick={handleImport}
                disabled={busy || !preview || selected.size === 0}
                className="px-5 py-2 bg-indigo-500 hover:bg-indigo-600 disabled:opacity-50 text-white text-sm font-medium rounded-lg transition-colors shadow-sm"
              >
                {messages.import_confirm}
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                onClick={onClose}
                className="px-4 py-2 text-sm text-slate-600 dark:text-gray-400 hover:bg-slate-50 dark:hover:bg-gray-700 rounded-lg transition-colors"
              >
                {messages.import_close}
              </button>
              <button
                type="button"
                onClick={copyExport}
                disabled={!exportJson}
                className="px-5 py-2 bg-indigo-500 hover:bg-indigo-600 disabled:opacity-50 text-white text-sm font-medium rounded-lg transition-colors shadow-sm"
              >
                {copied ? messages.export_copied : messages.export_copy}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
