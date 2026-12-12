import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import {
  AppConfig,
  AudioDeviceInfo,
  HistoryEntry,
  LANGUAGE_PRESETS,
  PlatformInfo,
} from "./types";

let currentConfig: AppConfig;
let recordingTarget: "dictate" | "edit" | null = null;
let pendingLeftAlt = false;
let pendingHotkeyRequest = false;
let historyRequest = 0;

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
const settingsStatus = document.getElementById("settings-status") as HTMLParagraphElement;

async function initUpdates() {
  const card = document.querySelector<HTMLElement>("#updates-card")!;
  const version = document.querySelector<HTMLElement>("#update-version")!;
  const status = document.querySelector<HTMLElement>("#update-status")!;
  const checkBtn = document.querySelector<HTMLButtonElement>("#check-update-btn")!;
  const installBtn = document.querySelector<HTMLButtonElement>("#install-update-btn")!;
  let available: string | null = null;

  function updateStatus(message: string, kind = "info") {
    status.textContent = message;
    status.className = `status-msg ${kind}`;
  }

  async function check(userInitiated: boolean) {
    checkBtn.disabled = true;
    installBtn.classList.add("hidden");
    available = null;
    if (userInitiated) updateStatus("Checking GitHub for updates…");
    try {
      available = await invoke<string | null>("check_app_update");
      if (available) {
        updateStatus(`VoxType ${available} is available. Save any settings before installing.`);
        installBtn.classList.remove("hidden");
      } else if (userInitiated) {
        updateStatus("You’re running the latest version.", "ok");
      }
    } catch (err) {
      if (userInitiated) updateStatus(String(err), "err");
    } finally {
      checkBtn.disabled = false;
    }
  }

  checkBtn.onclick = () => void check(true);
  installBtn.onclick = async () => {
    if (!available) return;
    checkBtn.disabled = true;
    installBtn.disabled = true;
    updateStatus("Downloading and verifying the update. VoxType will restart to finish installation.");
    try {
      await invoke("install_app_update", { version: available });
    } catch (err) {
      updateStatus(String(err), "err");
    } finally {
      checkBtn.disabled = false;
      installBtn.disabled = false;
    }
  };

  version.textContent = `Installed version ${await getVersion()}`;
  card.classList.remove("hidden");
  await check(false);
}

function showFeedback(message: string, kind: "ok" | "err" | "info" = "err") {
  settingsStatus.textContent = message;
  settingsStatus.className = `status-msg ${kind}`;
}

function formatHotkey(combo: string): string {
  if (!combo) return "Not set";
  const labels: Record<string, string> = {
    ctrl: "Ctrl",
    alt: "Alt",
    left_alt: "Left Alt",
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
    const active = b.dataset.tab === tabName;
    b.classList.toggle("active", active);
    if (active) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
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
  pendingLeftAlt = false;
  recordingTarget = null;
  dictateHkBtn.classList.remove("recording");
  editHkBtn.classList.remove("recording");
  dictateHkBtn.textContent = "Change Hotkey";
  editHkBtn.textContent = "Change Hotkey";
  dictateHkDisplay.textContent = formatHotkey(currentConfig.dictate_hotkey);
  editHkDisplay.textContent = formatHotkey(currentConfig.edit_hotkey);
  try {
    await invoke("set_hotkey_suspended", { suspended: false });
  } catch (err) {
    showFeedback(String(err));
  }
}

async function startHotkeyRecording(target: "dictate" | "edit") {
  if (pendingHotkeyRequest) return;
  pendingHotkeyRequest = true;
  const wasRecording = recordingTarget === target;
  try {
    await stopHotkeyRecording();
    if (wasRecording) return;
    await invoke("set_hotkey_suspended", { suspended: true });
    if (!document.hasFocus()) {
      await invoke("set_hotkey_suspended", { suspended: false });
      return;
    }
    recordingTarget = target;

    const btn = target === "dictate" ? dictateHkBtn : editHkBtn;
    const disp = target === "dictate" ? dictateHkDisplay : editHkDisplay;
    btn.classList.add("recording");
    btn.textContent = "Press keys… (Esc)";
    disp.textContent = "Listening for shortcut…";
    showFeedback(target === "dictate"
      ? "Tap Left Alt, press a key combination, or press F1–F12. Esc cancels."
      : "Press a modifier plus a key, or F1–F12. Esc cancels.", "info");
  } catch (err) {
    showFeedback(String(err));
  } finally {
    pendingHotkeyRequest = false;
  }
}

function normalizeDomKey(e: KeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return null;
  if (e.code === "Space" || e.key === " ") return "space";
  if (e.key === "Enter") return "enter";
  if (e.key === "Tab") return "tab";
  if (e.key === "Backspace") return "backspace";
  if (e.key === "Delete") return "delete";
  if (/^F([1-9]|1[0-2])$/i.test(e.key)) return e.key.toLowerCase();
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3).toLowerCase();
  if (/^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
  return null;
}

window.addEventListener("blur", () => void stopHotkeyRecording());
window.addEventListener("keyup", (e) => {
  if (!pendingLeftAlt || recordingTarget !== "dictate" || e.code !== "AltLeft") return;
  e.preventDefault();
  currentConfig.dictate_hotkey = "left_alt";
  void stopHotkeyRecording();
  showFeedback("Left Alt recorded. Save Settings to apply it.", "info");
});
window.addEventListener("keydown", (e) => {
  if (!recordingTarget) return;
  e.preventDefault();
  e.stopPropagation();

  if (e.repeat) return;
  pendingLeftAlt = recordingTarget === "dictate" && e.code === "AltLeft"
    && !e.ctrlKey && !e.shiftKey && !e.metaKey;

  if (e.key === "Escape") {
    showFeedback("Shortcut change canceled.", "info");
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
  if (parts.length === 0 && !/^f\d/.test(mainKey)) {
    showFeedback("Press a modifier plus a key, or F1–F12.");
    return;
  }
  parts.push(mainKey);

  const combo = parts.join("+");
  if (recordingTarget === "dictate") {
    currentConfig.dictate_hotkey = combo;
  } else {
    currentConfig.edit_hotkey = combo;
  }
  void stopHotkeyRecording();
  showFeedback("Shortcut recorded. Save Settings to apply it.", "info");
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
    del.setAttribute("aria-label", `Remove ${term}`);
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
  let devices: AudioDeviceInfo[];
  try {
    devices = await invoke<AudioDeviceInfo[]>("list_microphones");
  } catch (err) {
    showFeedback(`Couldn’t list microphones. ${err}`);
    devices = [];
  }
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
  if (selected && !devices.some((device) => device.name === selected)) {
    micSelect.append(new Option(`${selected} (unavailable)`, selected));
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
  const request = ++historyRequest;
  const query = historySearch.value;
  let entries: HistoryEntry[];
  try {
    entries = await invoke<HistoryEntry[]>("get_history", { query });
  } catch (err) {
    if (request === historyRequest) showFeedback(`Couldn’t load history. ${err}`);
    return;
  }
  if (request !== historyRequest) return;
  historyList.innerHTML = "";
  if (entries.length === 0) {
    const empty = document.createElement("p");
    empty.className = "hint";
    empty.style.textAlign = "center";
    empty.style.padding = "36px 0";
    empty.textContent = query.trim() ? "No matching transcriptions." : "No transcriptions yet.";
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
      try {
        if (!await invoke<boolean>("copy_text", { text: entry.text })) {
          showFeedback("Couldn’t copy this transcription.");
          return;
        }
        copyBtn.textContent = "Copied!";
        setTimeout(() => (copyBtn.textContent = "Copy"), 1100);
      } catch (err) {
        showFeedback(String(err));
      }
    };

    const delBtn = document.createElement("button");
    delBtn.className = "btn";
    delBtn.textContent = "×";
    delBtn.setAttribute("aria-label", "Delete transcription");
    delBtn.onclick = async () => {
      try {
        await invoke("delete_history_entry", { id: entry.id });
        await loadHistory();
      } catch (err) {
        showFeedback(String(err));
      }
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
  if (platform.os_kind === "windows") {
    void initUpdates().catch((err) => showFeedback(`Couldn’t initialize updates. ${err}`));
  }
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
    previewPillBtn.onclick = () => void invoke("preview_pill").catch((err) => showFeedback(String(err)));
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
      setStatus(models.length
        ? `Loaded ${models.length} models. Choose a model from the list and test it.`
        : "No compatible models were found.", models.length ? "ok" : "info");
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
    if (!window.confirm("Permanently clear all transcription history?")) return;
    try {
      await invoke("clear_history");
      await loadHistory();
    } catch (err) {
      showFeedback(String(err));
    }
  };

  saveBtn.onclick = async () => {
    saveBtn.disabled = true;
    try {
      await stopHotkeyRecording();
      currentConfig = await invoke<AppConfig>("save_app_config", {
        newConfig: collectConfig(),
      });
      showFeedback("Settings saved.", "ok");
    } catch (err) {
      showFeedback(`Save failed. ${err}`);
    } finally {
      saveBtn.disabled = false;
    }
  };

  await listen<string>("open-tab", (e) => switchTab(e.payload));
  switchTab(await invoke<string>("get_settings_tab"));
  await listen("history-updated", () => void loadHistory());
  saveBtn.disabled = false;
}

void init().catch((err) => showFeedback(`Couldn’t load settings. ${err}`));
