import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AppConfig,
  AudioDeviceInfo,
  HistoryEntry,
  LANGUAGE_PRESETS,
  PlatformInfo,
} from "./types";

let currentConfig: AppConfig;
let recordingTarget: "dictate" | "edit" | null = null;

// DOM refs
const platformBadge = document.getElementById("platform-badge") as HTMLSpanElement;
const configPathLabel = document.getElementById("config-path-label") as HTMLSpanElement;
const dictateHkDisplay = document.getElementById("dictate-hk-display") as HTMLSpanElement;
const dictateHkBtn = document.getElementById("dictate-hk-btn") as HTMLButtonElement;
const editHkDisplay = document.getElementById("edit-hk-display") as HTMLSpanElement;
const editHkBtn = document.getElementById("edit-hk-btn") as HTMLButtonElement;
const autoDetectCb = document.getElementById("auto-detect-selection") as HTMLInputElement;
const restoreClipCb = document.getElementById("restore-clipboard") as HTMLInputElement;
const micSelect = document.getElementById("mic-select") as HTMLSelectElement;
const refreshMicsBtn = document.getElementById("refresh-mics-btn") as HTMLButtonElement;
const linuxWarning = document.getElementById("linux-warning") as HTMLParagraphElement;

const apiKeyInput = document.getElementById("api-key-input") as HTMLInputElement;
const toggleKeyBtn = document.getElementById("toggle-key-btn") as HTMLButtonElement;
const testKeyBtn = document.getElementById("test-key-btn") as HTMLButtonElement;
const apiStatus = document.getElementById("api-status") as HTMLParagraphElement;
const modelInput = document.getElementById("model-input") as HTMLInputElement;
const modelOptions = document.getElementById("model-options") as HTMLDataListElement;
const fetchModelsBtn = document.getElementById("fetch-models-btn") as HTMLButtonElement;
const toneSelect = document.getElementById("tone-select") as HTMLSelectElement;
const langPresetSelect = document.getElementById("lang-preset-select") as HTMLSelectElement;
const langPromptInput = document.getElementById("lang-prompt-input") as HTMLTextAreaElement;

const dictInput = document.getElementById("dict-input") as HTMLInputElement;
const dictAddBtn = document.getElementById("dict-add-btn") as HTMLButtonElement;
const dictList = document.getElementById("dict-list") as HTMLDivElement;

const historySearch = document.getElementById("history-search") as HTMLInputElement;
const historyClearBtn = document.getElementById("history-clear-btn") as HTMLButtonElement;
const historyList = document.getElementById("history-list") as HTMLDivElement;
const saveBtn = document.getElementById("save-btn") as HTMLButtonElement;

function formatHotkey(combo: string): string {
  if (!combo) return "Not set";
  const labels: Record<string, string> = {
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
    cmd: "Super",
    space: "Space",
    enter: "Enter",
    tab: "Tab",
    esc: "Esc",
    backspace: "Backspace",
    delete: "Delete",
  };
  return combo
    .split("+")
    .filter(Boolean)
    .map((p) => {
      const k = p.toLowerCase();
      if (labels[k]) return labels[k];
      return k.length === 1 || k.startsWith("f") ? k.toUpperCase() : k;
    })
    .join(" + ");
}

function switchTab(tabName: string) {
  document.querySelectorAll<HTMLButtonElement>(".tab").forEach((b) => {
    b.classList.toggle("active", b.dataset.tab === tabName);
  });
  document.querySelectorAll<HTMLElement>(".panel").forEach((p) => {
    p.classList.toggle("active", p.id === `tab-${tabName}`);
  });
  if (tabName === "history") {
    void loadHistory();
  }
}

function setStatus(text: string, kind: "ok" | "err" | "info" | "") {
  apiStatus.textContent = text;
  apiStatus.className = `status-msg ${kind}`;
}

async function stopHotkeyRecording() {
  if (!recordingTarget) return;
  recordingTarget = null;
  dictateHkBtn.classList.remove("recording");
  editHkBtn.classList.remove("recording");
  dictateHkBtn.textContent = "Change Hotkey";
  editHkBtn.textContent = "Change Hotkey";
  dictateHkDisplay.textContent = formatHotkey(currentConfig.dictate_hotkey);
  editHkDisplay.textContent = formatHotkey(currentConfig.edit_hotkey);
  await invoke("set_hotkey_suspended", { suspended: false });
}

async function startHotkeyRecording(target: "dictate" | "edit") {
  if (recordingTarget === target) {
    await stopHotkeyRecording();
    return;
  }
  await stopHotkeyRecording();
  recordingTarget = target;
  await invoke("set_hotkey_suspended", { suspended: true });

  const btn = target === "dictate" ? dictateHkBtn : editHkBtn;
  const disp = target === "dictate" ? dictateHkDisplay : editHkDisplay;
  btn.classList.add("recording");
  btn.textContent = "Press keys… (Esc)";
  disp.textContent = "Listening for shortcut…";
}

function normalizeDomKey(e: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return null;
  if (e.code === "Space" || e.key === " ") return "space";
  if (e.key === "Enter") return "enter";
  if (e.key === "Tab") return "tab";
  if (e.key === "Backspace") return "backspace";
  if (e.key === "Delete") return "delete";
  if (/^F\d{1,2}$/i.test(e.key)) return e.key.toLowerCase();
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3).toLowerCase();
  if (/^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
  if (e.key.length === 1) return e.key.toLowerCase();
  return null;
}

window.addEventListener("keydown", (e) => {
  if (!recordingTarget) return;
  e.preventDefault();
  e.stopPropagation();

  if (e.key === "Escape") {
    void stopHotkeyRecording();
    return;
  }

  const mainKey = normalizeDomKey(e);
  if (!mainKey) return;

  const parts: string[] = [];
  if (e.ctrlKey) parts.push("ctrl");
  if (e.altKey) parts.push("alt");
  if (e.shiftKey) parts.push("shift");
  if (e.metaKey) parts.push("cmd");
  parts.push(mainKey);

  const combo = parts.join("+");
  if (recordingTarget === "dictate") {
    currentConfig.dictate_hotkey = combo;
  } else {
    currentConfig.edit_hotkey = combo;
  }
  void stopHotkeyRecording();
});

function renderDictionary() {
  dictList.innerHTML = "";
  if (currentConfig.custom_dictionary.length === 0) {
    const empty = document.createElement("p");
    empty.className = "hint";
    empty.textContent = "No custom words added yet.";
    dictList.appendChild(empty);
    return;
  }

  currentConfig.custom_dictionary.forEach((term, idx) => {
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.textContent = term;
    const del = document.createElement("button");
    del.textContent = "×";
    del.title = "Remove";
    del.onclick = () => {
      currentConfig.custom_dictionary.splice(idx, 1);
      renderDictionary();
    };
    chip.appendChild(del);
    dictList.appendChild(chip);
  });
}

function addDictionaryTerm() {
  const val = dictInput.value.trim();
  if (!val) return;
  if (!currentConfig.custom_dictionary.some((t) => t.toLowerCase() === val.toLowerCase())) {
    currentConfig.custom_dictionary.push(val);
    renderDictionary();
  }
  dictInput.value = "";
}

async function populateMicrophones(selected: string | null) {
  const devices = await invoke<AudioDeviceInfo[]>("list_microphones");
  micSelect.innerHTML = "";
  const defOpt = document.createElement("option");
  defOpt.value = "";
  defOpt.textContent = "System Default Microphone";
  micSelect.appendChild(defOpt);

  for (const dev of devices) {
    const opt = document.createElement("option");
    opt.value = dev.name;
    opt.textContent = dev.is_default ? `${dev.name} (Default)` : dev.name;
    micSelect.appendChild(opt);
  }
  micSelect.value = selected ?? "";
}

function collectConfig(): AppConfig {
  const modeRadio = document.querySelector<HTMLInputElement>(
    'input[name="trigger-mode"]:checked'
  );
  return {
    ...currentConfig,
    gemini_api_key: apiKeyInput.value.trim(),
    model_name: modelInput.value.trim() || "gemini-3.5-flash-lite",
    trigger_mode: modeRadio?.value === "hold" ? "hold" : "toggle",
    auto_detect_selection: autoDetectCb.checked,
    restore_clipboard: restoreClipCb.checked,
    input_device_name: micSelect.value || null,
    tone_mode: toneSelect.value as AppConfig["tone_mode"],
    language_preset: langPresetSelect.value,
    language_instruction: langPromptInput.value.trim(),
  };
}

async function loadHistory() {
  const entries = await invoke<HistoryEntry[]>("get_history", {
    query: historySearch.value,
  });
  historyList.innerHTML = "";
  if (entries.length === 0) {
    const empty = document.createElement("p");
    empty.className = "hint";
    empty.style.textAlign = "center";
    empty.style.padding = "36px 0";
    empty.textContent = "No transcriptions yet. Press your dictation hotkey to get started!";
    historyList.appendChild(empty);
    return;
  }

  for (const entry of entries) {
    const card = document.createElement("div");
    card.className = "history-card";

    const meta = document.createElement("div");
    meta.className = "history-meta";

    const kind = document.createElement("span");
    kind.className = `kind-pill ${entry.kind}`;
    kind.textContent = entry.kind === "edit" ? "Voice Edit" : "Dictate";

    const ts = document.createElement("span");
    ts.textContent = `${entry.timestamp} • ${entry.tone}`;

    meta.append(kind, ts);

    if (entry.latency_ms > 0) {
      const lat = document.createElement("span");
      lat.className = "latency-pill";
      lat.textContent = `${entry.latency_ms} ms`;
      meta.appendChild(lat);
    }

    const spacer = document.createElement("span");
    spacer.className = "spacer";

    const copyBtn = document.createElement("button");
    copyBtn.className = "btn";
    copyBtn.textContent = "Copy";
    copyBtn.onclick = async () => {
      await invoke("copy_text", { text: entry.text });
      copyBtn.textContent = "Copied!";
      setTimeout(() => (copyBtn.textContent = "Copy"), 1100);
    };

    const delBtn = document.createElement("button");
    delBtn.className = "btn";
    delBtn.textContent = "×";
    delBtn.onclick = async () => {
      await invoke("delete_history_entry", { id: entry.id });
      await loadHistory();
    };

    meta.append(spacer, copyBtn, delBtn);

    const body = document.createElement("div");
    body.className = "history-text";
    body.textContent = entry.text;

    card.append(meta, body);
    historyList.appendChild(card);
  }
}

async function init() {
  // Populate language presets
  for (const name of Object.keys(LANGUAGE_PRESETS)) {
    const opt = document.createElement("option");
    opt.value = name;
    opt.textContent = name;
    langPresetSelect.appendChild(opt);
  }

  const [platform, cfg, cfgPath] = await Promise.all([
    invoke<PlatformInfo>("get_platform_info"),
    invoke<AppConfig>("get_config"),
    invoke<string>("get_config_file_path"),
  ]);

  currentConfig = cfg;
  platformBadge.textContent = platform.summary;
  configPathLabel.textContent = `Config: ${cfgPath}`;

  if (platform.missing_linux_tools.length > 0) {
    linuxWarning.textContent = `Linux helper tools recommended: ${platform.missing_linux_tools.join(", ")}`;
    linuxWarning.classList.remove("hidden");
  }

  dictateHkDisplay.textContent = formatHotkey(cfg.dictate_hotkey);
  editHkDisplay.textContent = formatHotkey(cfg.edit_hotkey);

  const radio = document.querySelector<HTMLInputElement>(
    `input[name="trigger-mode"][value="${cfg.trigger_mode}"]`
  );
  if (radio) radio.checked = true;

  autoDetectCb.checked = cfg.auto_detect_selection;
  restoreClipCb.checked = cfg.restore_clipboard;
  apiKeyInput.value = cfg.gemini_api_key;
  modelInput.value = cfg.model_name;
  toneSelect.value = cfg.tone_mode;
  langPresetSelect.value = LANGUAGE_PRESETS[cfg.language_preset] !== undefined
    ? cfg.language_preset
    : "Custom";
  langPromptInput.value = cfg.language_instruction;

  renderDictionary();
  await populateMicrophones(cfg.input_device_name);
  await loadHistory();

  // Events
  document.querySelectorAll<HTMLButtonElement>(".tab").forEach((b) => {
    b.onclick = () => switchTab(b.dataset.tab || "general");
  });

  dictateHkBtn.onclick = () => void startHotkeyRecording("dictate");
  editHkBtn.onclick = () => void startHotkeyRecording("edit");
  const previewPillBtn = document.getElementById("preview-pill-btn") as HTMLButtonElement | null;
  if (previewPillBtn) {
    previewPillBtn.onclick = () => void invoke("preview_pill");
  }
  refreshMicsBtn.onclick = () => void populateMicrophones(micSelect.value || null);

  toggleKeyBtn.onclick = () => {
    const isPass = apiKeyInput.type === "password";
    apiKeyInput.type = isPass ? "text" : "password";
    toggleKeyBtn.textContent = isPass ? "Hide" : "Show";
  };

  testKeyBtn.onclick = async () => {
    testKeyBtn.disabled = true;
    setStatus("Testing Gemini API connection…", "info");
    try {
      const msg = await invoke<string>("test_api_key", {
        configOverride: collectConfig(),
      });
      setStatus(msg, "ok");
    } catch (err) {
      setStatus(String(err), "err");
    } finally {
      testKeyBtn.disabled = false;
    }
  };

  fetchModelsBtn.onclick = async () => {
    fetchModelsBtn.disabled = true;
    setStatus("Fetching available Gemini models…", "info");
    try {
      const models = await invoke<string[]>("fetch_gemini_models", {
        configOverride: collectConfig(),
      });
      modelOptions.innerHTML = "";
      for (const m of models) {
        const opt = document.createElement("option");
        opt.value = m;
        modelOptions.appendChild(opt);
      }
      if (models.length > 0 && !models.includes(modelInput.value)) {
        modelInput.value = models[0];
      }
      setStatus(`Loaded ${models.length} live models. Active: ${modelInput.value}`, "ok");
    } catch (err) {
      setStatus(String(err), "err");
    } finally {
      fetchModelsBtn.disabled = false;
    }
  };

  langPresetSelect.onchange = () => {
    const presetText = LANGUAGE_PRESETS[langPresetSelect.value];
    if (presetText) langPromptInput.value = presetText;
  };

  dictAddBtn.onclick = addDictionaryTerm;
  dictInput.onkeydown = (e) => {
    if (e.key === "Enter") addDictionaryTerm();
  };

  historySearch.oninput = () => void loadHistory();
  historyClearBtn.onclick = async () => {
    await invoke("clear_history");
    await loadHistory();
  };

  saveBtn.onclick = async () => {
    try {
      currentConfig = await invoke<AppConfig>("save_app_config", {
        newConfig: collectConfig(),
      });
      saveBtn.textContent = "Saved!";
      setTimeout(() => (saveBtn.textContent = "Save Settings"), 1300);
    } catch (err) {
      setStatus(`Save failed: ${err}`, "err");
    }
  };

  await listen<string>("open-tab", (e) => switchTab(e.payload));
  await listen("history-updated", () => void loadHistory());
}

void init();
