import { useState } from "react";
import { useI18n, t } from "../i18n";

interface Props {
  sourceName: string;
  onClose: () => void;
  onDuplicate: (targetName: string) => void;
}

export function DuplicateEnvironmentModal({ sourceName, onClose, onDuplicate }: Props) {
  const { messages } = useI18n();
  const [target, setTarget] = useState(`${sourceName}-copy`);

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const name = target.trim();
    if (!name || name === sourceName) return;
    onDuplicate(name);
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      <div className="absolute inset-0 bg-black/30 backdrop-blur-sm" onClick={onClose} />
      <div className="relative bg-white dark:bg-gray-800 rounded-2xl shadow-2xl w-full max-w-md mx-4 overflow-hidden">
        <div className="px-6 py-5 border-b border-slate-100 dark:border-gray-700">
          <h3 className="text-lg font-bold text-slate-800 dark:text-white">{messages.duplicate_environment}</h3>
          <p className="text-xs text-slate-400 dark:text-gray-500 mt-1">{sourceName}</p>
        </div>
        <form onSubmit={handleSubmit} className="p-6 space-y-4">
          <div>
            <label className="block text-sm font-medium text-slate-700 dark:text-gray-300 mb-1.5">
              {messages.duplicate_target}
            </label>
            <input
              type="text"
              value={target}
              onChange={(e) => setTarget(e.target.value)}
              placeholder={messages.duplicate_target_placeholder}
              autoFocus
              onFocus={(e) => e.currentTarget.select()}
              className="w-full px-3 py-2.5 border border-slate-200 dark:border-gray-600 bg-white dark:bg-gray-700 rounded-xl text-sm text-slate-800 dark:text-gray-200 placeholder:text-slate-300 dark:placeholder:text-gray-500 focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-400 transition-shadow"
            />
            <p className="text-[11px] text-slate-400 dark:text-gray-500 mt-1.5">
              {t(messages.duplicate_hint, { name: sourceName })}
            </p>
          </div>
          <div className="flex justify-end gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 text-sm text-slate-600 dark:text-gray-400 hover:bg-slate-50 dark:hover:bg-gray-700 rounded-lg transition-colors"
            >
              {messages.cancel}
            </button>
            <button
              type="submit"
              disabled={!target.trim() || target.trim() === sourceName}
              className="px-5 py-2 bg-indigo-500 hover:bg-indigo-600 disabled:opacity-40 disabled:cursor-not-allowed text-white text-sm font-medium rounded-lg transition-colors shadow-sm"
            >
              {messages.duplicate}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
