export interface PlatformInfo {
  os_kind: string;
  display_server: string;
  summary: string;
  missing_linux_tools: string[];
}

export interface AudioDeviceInfo {
  name: string;
  is_default: boolean;
}

export interface AppConfig {
  gemini_api_key: string;
  model_name: string;
  dictate_hotkey: string;
  shortcut_defaults_version: number;
  edit_hotkey: string;
  trigger_mode: "toggle" | "hold";
  auto_detect_selection: boolean;
  input_device_name: string | null;
  restore_clipboard: boolean;
  tone_mode: "natural" | "professional" | "coding" | "verbatim";
  language_preset: string;
  language_instruction: string;
  custom_dictionary: string[];
}

export interface HistoryEntry {
  id: string;
  timestamp: string;
  kind: "dictate" | "edit";
  tone: string;
  text: string;
  selected_source: string;
  latency_ms: number;
}

export const LANGUAGE_PRESETS: Record<string, string> = {
  "Multilingual (Arabic / Iraqi + English Tech)":
    "Support multilingual speech naturally, including Arabic (including Iraqi Arabic) mixed with English technical terms. Keep English words, frameworks, libraries, and technical terms in English script, and keep Arabic words in clean Arabic script.",
  "Auto-Detect (Any Language)":
    "Automatically detect the spoken language(s) and preserve natural code-switching in each language's native script.",
  "English Only": "Transcribe and polish strictly in natural, fluent English.",
  "Arabic (Modern Standard / Clean)":
    "Transcribe and polish in clean, natural Arabic while keeping English technical terms, acronyms, and proper nouns in English script.",
  Custom: "",
};
