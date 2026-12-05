import { createContext, useContext } from "react";

export type Locale = "en" | "zh";

export interface Messages {
  app_title: string;
  active_count: string;
  new_environment: string;
  select_environment: string;
  select_environment_hint: string;
  no_environments: string;
  no_environments_hint: string;
  tab_hosts: string;
  tab_vars: string;
  duplicate: string;
  duplicate_environment: string;
  duplicate_target: string;
  duplicate_target_placeholder: string;
  duplicate_hint: string;
  vars_count: string;
  hosts_count: string;
  enable: string;
  disable: string;
  delete_confirm: string;
  // Group editor
  active: string;
  inactive: string;
  key: string;
  value: string;
  mode: string;
  add: string;
  no_vars: string;
  no_vars_hint: string;
  no_hosts: string;
  no_hosts_hint: string;
  mode_override: string;
  mode_prepend: string;
  mode_append: string;
  remove: string;
  ip_address: string;
  hostname: string;
  // Create modal
  create_environment: string;
  environment_name: string;
  environment_name_placeholder: string;
  description: string;
  description_placeholder: string;
  priority: string;
  priority_hint: string;
  cancel: string;
  create: string;
  // Settings
  theme: string;
  theme_light: string;
  theme_dark: string;
  theme_system: string;
  language: string;
  // Import / export (config migration)
  import_export: string;
  import_config: string;
  export_config: string;
  import_source: string;
  import_source_hint: string;
  import_choose_file: string;
  import_paste_placeholder: string;
  import_preview: string;
  import_mode: string;
  import_mode_skip: string;
  import_mode_skip_hint: string;
  import_mode_overwrite: string;
  import_mode_overwrite_hint: string;
  import_mode_rename: string;
  import_mode_rename_hint: string;
  import_environments: string;
  import_select_all: string;
  import_select_none: string;
  import_exists: string;
  import_confirm: string;
  import_close: string;
  import_result: string;
  import_renamed: string;
  import_failed: string;
  export_copy: string;
  export_copied: string;
  export_hint: string;
  sync_hosts: string;
}

const en: Messages = {
  app_title: "EnvShelf",
  active_count: "{active}/{total} active",
  new_environment: "New Environment",
  select_environment: "Select an environment to manage",
  select_environment_hint: "Or create a new environment to get started",
  no_environments: "No environments yet",
  no_environments_hint: "Click + to create one",
  tab_hosts: "Hosts Mapping",
  tab_vars: "Environment Variables",
  duplicate: "Duplicate",
  duplicate_environment: "Duplicate Environment",
  duplicate_target: "New environment name",
  duplicate_target_placeholder: "e.g. dev-copy",
  duplicate_hint: "Copies variables and hosts entries from \"{name}\". The copy starts inactive.",
  vars_count: "{n} vars",
  hosts_count: "{n} hosts",
  enable: "Enable",
  disable: "Disable",
  delete_confirm: 'Delete "{name}"?',
  active: "Active",
  inactive: "Inactive",
  key: "Key",
  value: "Value",
  mode: "Mode",
  add: "Add",
  no_vars: "No variables yet",
  no_vars_hint: "Use the form above to add key-value pairs",
  no_hosts: "No hosts entries yet",
  no_hosts_hint: "Use the form above to add IP-hostname mappings",
  mode_override: "Override",
  mode_prepend: "Prepend",
  mode_append: "Append",
  remove: "Remove",
  ip_address: "IP Address",
  hostname: "Hostname",
  create_environment: "Create Environment",
  environment_name: "Environment Name",
  environment_name_placeholder: "e.g. local-fullstack, staging",
  description: "Description",
  description_placeholder: "What is this environment for?",
  priority: "Priority",
  priority_hint: "higher wins conflicts",
  cancel: "Cancel",
  create: "Create",
  theme: "Theme",
  theme_light: "Light",
  theme_dark: "Dark",
  theme_system: "System",
  language: "Language",
  import_export: "Import / Export",
  import_config: "Import Configuration",
  export_config: "Export Configuration",
  import_source: "Configuration file",
  import_source_hint: "Paste the exported JSON, or pick a .json file.",
  import_choose_file: "Choose file",
  import_paste_placeholder: '{ "version": 2, "groups": [ ... ] }',
  import_preview: "Preview",
  import_mode: "Conflict strategy",
  import_mode_skip: "Skip",
  import_mode_skip_hint: "Keep the local environment, ignore the incoming one",
  import_mode_overwrite: "Overwrite",
  import_mode_overwrite_hint: "Replace the local environment with the incoming one",
  import_mode_rename: "Rename",
  import_mode_rename_hint: 'Import as "<name>-imported", keeping both',
  import_environments: "Environments to migrate",
  import_select_all: "Select all",
  import_select_none: "Clear",
  import_exists: "exists",
  import_confirm: "Migrate selected",
  import_close: "Close",
  import_result:
    "Imported {imported}, overwritten {overwritten}, skipped {skipped}, renamed {renamed}, failed {failed}",
  import_renamed: "Renamed",
  import_failed: "Failed",
  export_copy: "Copy JSON",
  export_copied: "Copied to clipboard",
  export_hint: "Copy the JSON below and keep it as a backup or move it to another machine.",
  sync_hosts: "Sync Hosts",
};

const zh: Messages = {
  app_title: "EnvShelf",
  active_count: "{active}/{total} 已启用",
  new_environment: "新建环境",
  select_environment: "选择一个环境进行管理",
  select_environment_hint: "或新建一个环境开始使用",
  no_environments: "暂无环境",
  no_environments_hint: "点击 + 新建一个",
  tab_hosts: "域名映射",
  tab_vars: "环境变量",
  duplicate: "复制",
  duplicate_environment: "复制环境",
  duplicate_target: "新环境名称",
  duplicate_target_placeholder: "例如 dev-copy",
  duplicate_hint: "复制 \"{name}\" 的环境变量和域名映射，副本默认不启用。",
  vars_count: "{n} 个变量",
  hosts_count: "{n} 条映射",
  enable: "启用",
  disable: "禁用",
  delete_confirm: '确定删除 "{name}" 吗？',
  active: "已启用",
  inactive: "未启用",
  key: "键名",
  value: "值",
  mode: "模式",
  add: "添加",
  no_vars: "暂无环境变量",
  no_vars_hint: "使用上方表单添加键值对",
  no_hosts: "暂无域名映射",
  no_hosts_hint: "使用上方表单添加 IP 和域名映射",
  mode_override: "覆盖",
  mode_prepend: "前置",
  mode_append: "追加",
  remove: "删除",
  ip_address: "IP 地址",
  hostname: "域名",
  create_environment: "创建环境",
  environment_name: "环境名称",
  environment_name_placeholder: "例如 local-fullstack, staging",
  description: "描述",
  description_placeholder: "这个环境用来做什么？",
  priority: "优先级",
  priority_hint: "高优先级覆盖低优先级",
  cancel: "取消",
  create: "创建",
  theme: "主题",
  theme_light: "浅色",
  theme_dark: "深色",
  theme_system: "跟随系统",
  language: "语言",
  import_export: "导入 / 导出",
  import_config: "导入配置",
  export_config: "导出配置",
  import_source: "配置文件",
  import_source_hint: "粘贴导出的 JSON，或选择一个 .json 文件。",
  import_choose_file: "选择文件",
  import_paste_placeholder: '{ "version": 2, "groups": [ ... ] }',
  import_preview: "预览",
  import_mode: "同名环境处理",
  import_mode_skip: "跳过",
  import_mode_skip_hint: "保留本地环境，忽略文件中的同名项",
  import_mode_overwrite: "覆盖",
  import_mode_overwrite_hint: "用文件中的内容替换本地环境",
  import_mode_rename: "重命名",
  import_mode_rename_hint: '以「<名称>-imported」导入，两者都保留',
  import_environments: "要迁移的环境",
  import_select_all: "全选",
  import_select_none: "清空",
  import_exists: "已存在",
  import_confirm: "迁移选中项",
  import_close: "关闭",
  import_result:
    "已导入 {imported}，已覆盖 {overwritten}，已跳过 {skipped}，已重命名 {renamed}，失败 {failed}",
  import_renamed: "重命名",
  import_failed: "失败",
  export_copy: "复制 JSON",
  export_copied: "已复制到剪贴板",
  export_hint: "复制下方 JSON，可作为备份或迁移到其他机器。",
  sync_hosts: "同步 Hosts",
};

const locales: Record<Locale, Messages> = { en, zh };

export function getMessages(locale: Locale): Messages {
  return locales[locale];
}

export function t(msg: string, params?: Record<string, string | number>): string {
  if (!params) return msg;
  return Object.entries(params).reduce(
    (s, [k, v]) => s.replace(`{${k}}`, String(v)),
    msg
  );
}

export interface I18nContext {
  locale: Locale;
  messages: Messages;
  setLocale: (l: Locale) => void;
}

export const I18nCtx = createContext<I18nContext>({
  locale: "zh",
  messages: zh,
  setLocale: () => {},
});

export function useI18n() {
  return useContext(I18nCtx);
}
