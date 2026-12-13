import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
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
let historySearchTimer = 0;
let savedSnapshot = "";
let saving = false;

// DOM refs
const platformBadge = document.getElementById("platform-badge") as HTMLSpanElement;
const content = document.querySelector<HTMLElement>("#settings-content")!;
const shortcutInstruction = document.querySelector<HTMLElement>("#shortcut-instruction")!;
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
const dictionaryForm = document.querySelector<HTMLFormElement>("#dictionary-form")!;
const dictionaryEmpty = document.querySelector<HTMLElement>("#dictionary-empty")!;
const dictList = document.querySelector<HTMLUListElement>("#dict-list")!;

const historySearch = document.getElementById("history-search") as HTMLInputElement;
const historyClearBtn = document.getElementById("history-clear-btn") as HTMLButtonElement;
const historyList = document.querySelector<HTMLUListElement>("#history-list")!;
const historyBrowser = document.querySelector<HTMLElement>("#history-browser")!;
const historyDetail = document.querySelector<HTMLElement>("#history-detail")!;
const historyEmpty = document.querySelector<HTMLElement>("#history-empty-state")!;
let selectedHistoryId: string | undefined;
const historySummary = document.querySelector<HTMLElement>("#history-summary")!;
const historyDialog = document.querySelector<HTMLDialogElement>("#history-dialog")!;
const historyDate = new Intl.DateTimeFormat(undefined, {
  month: "short", day: "numeric", year: "numeric", hour: "numeric", minute: "2-digit",
});
const saveBtn = document.getElementById("save-btn") as HTMLButtonElement;
const settingsStatus = document.getElementById("settings-status") as HTMLParagraphElement;

async function initWindowControls() {
  const appWindow = getCurrentWindow();
  if (await appWindow.isDecorated()) return;

  const chrome = document.querySelector<HTMLElement>("#window-chrome")!;
  const minimize = document.querySelector<HTMLButtonElement>("#window-minimize")!;
  const maximize = document.querySelector<HTMLButtonElement>("#window-maximize")!;
  const close = document.querySelector<HTMLButtonElement>("#window-close")!;
  const [maximizeIcon, restoreIcon] = maximize.querySelectorAll("svg");

  async function updateMaximizeButton() {
    const maximized = await appWindow.isMaximized();
    const label = maximized ? "Restore window" : "Maximize";
    maximize.title = label;
    maximize.setAttribute("aria-label", label);
    maximizeIcon.toggleAttribute("hidden", maximized);
    restoreIcon.toggleAttribute("hidden", !maximized);
  }

  const reportWindowError = (err: unknown) => showFeedback(`Couldn’t control the window. ${err}`);
  minimize.addEventListener("click", () => void appWindow.minimize().catch(reportWindowError));
  maximize.addEventListener("click", () => void appWindow.toggleMaximize().catch(reportWindowError));
  close.addEventListener("click", () => void appWindow.close().catch(reportWindowError));
  chrome.closest(".app-shell")!.classList.add("has-window-controls");
  chrome.hidden = false;
  await appWindow.onResized(() => void updateMaximizeButton().catch(reportWindowError));
  await updateMaximizeButton();
}

async function initUpdates() {
  const navButton = document.querySelector<HTMLButtonElement>("#nav-updates")!;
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
    navButton.classList.remove("update-available");
    navButton.removeAttribute("aria-label");
    if (userInitiated) updateStatus("Checking GitHub for updates…");
    try {
      available = await invoke<string | null>("check_app_update");
      if (available) {
        navButton.classList.add("update-available");
        navButton.setAttribute("aria-label", "Updates, new version available");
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

  version.textContent = await getVersion().catch(() => "Version unavailable");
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

function switchTab(tabName: string, focusHeading = false) {
  const panel = document.getElementById(`tab-${tabName}`);
  if (!panel || document.getElementById(`nav-${tabName}`)?.classList.contains("hidden")) return;
  if (recordingTarget) void stopHotkeyRecording();
  document.querySelectorAll<HTMLButtonElement>(".tab").forEach((b) => {
    const active = b.dataset.tab === tabName;
    b.classList.toggle("active", active);
    if (active) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  });
  document.querySelectorAll<HTMLElement>(".panel").forEach((p) => {
    p.hidden = p !== panel;
    p.classList.toggle("active", p === panel);
  });
  content.scrollTop = 0;
  if (focusHeading) panel.querySelector("h1")?.focus({ preventScroll: true });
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
  dictateHkBtn.textContent = "Change";
  dictateHkBtn.setAttribute("aria-label", "Change dictation shortcut");
  editHkBtn.textContent = "Change";
  editHkBtn.setAttribute("aria-label", "Change voice edit shortcut");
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
    if (wasRecording) {
      updateSaveState();
      return;
    }
    await invoke("set_hotkey_suspended", { suspended: true });
    if (!document.hasFocus()) {
      await invoke("set_hotkey_suspended", { suspended: false });
      return;
    }
    recordingTarget = target;

    const btn = target === "dictate" ? dictateHkBtn : editHkBtn;
    const disp = target === "dictate" ? dictateHkDisplay : editHkDisplay;
    btn.classList.add("recording");
    btn.textContent = "Cancel";
    btn.setAttribute("aria-label", "Cancel shortcut capture");
    disp.textContent = "Press shortcut";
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
  updateSaveState();
  showFeedback("Left Alt captured.", "info");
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
  updateSaveState();
  showFeedback("Shortcut captured.", "info");
});

function makeIcon(name: string) {
  const ns = "http://www.w3.org/2000/svg";
  const icon = document.createElementNS(ns, "svg");
  icon.classList.add("icon");
  icon.setAttribute("aria-hidden", "true");
  const use = document.createElementNS(ns, "use");
  use.setAttribute("href", `#icon-${name}`);
  icon.append(use);
  return icon;
}

function renderDictionary() {
  dictList.replaceChildren();
  dictionaryEmpty.hidden = currentConfig.custom_dictionary.length > 0;
  currentConfig.custom_dictionary.forEach((term, idx) => {
    const row = document.createElement("li");
    row.className = "dict-term";
    const label = document.createElement("span");
    label.dir = "auto";
    label.textContent = term;
    const del = document.createElement("button");
    del.className = "btn quiet icon-btn";
    del.append(makeIcon("close"));
    del.title = "Remove";
    del.setAttribute("aria-label", `Remove ${term}`);
    del.onclick = () => {
      currentConfig.custom_dictionary.splice(idx, 1);
      renderDictionary();
      updateSaveState();
      const next = dictList.querySelectorAll("button")[idx] ?? dictList.querySelector("li:last-child button");
      if (next instanceof HTMLButtonElement) next.focus();
      else dictInput.focus();
    };
    row.append(label, del);
    dictList.appendChild(row);
  });
}

function addDictionaryTerm() {
  const val = dictInput.value.trim();
  if (!val) return;
  if (currentConfig.custom_dictionary.some((t) => t.toLowerCase() === val.toLowerCase())) {
    showFeedback("That term is already in your dictionary.");
    dictInput.focus();
    return;
  }
  currentConfig.custom_dictionary.push(val);
  renderDictionary();
  dictInput.value = "";
  dictInput.focus();
  updateSaveState();
}

async function populateMicrophones(selected: string | null) {
  refreshMicsBtn.disabled = true;
  let devices: AudioDeviceInfo[];
  try {
    devices = await invoke<AudioDeviceInfo[]>("list_microphones");
  } catch (err) {
    showFeedback(`Couldn’t list microphones. ${err}`);
    return;
  } finally {
    refreshMicsBtn.disabled = false;
  }
  micSelect.innerHTML = "";
  const defOpt = document.createElement("option");
  defOpt.value = "";
  defOpt.textContent = "System default";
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
    custom_dictionary: [...currentConfig.custom_dictionary],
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

function updateSaveState() {
  if (!savedSnapshot) return;
  const dirty = JSON.stringify(collectConfig()) !== savedSnapshot;
  saveBtn.disabled = saving || !dirty;
  if (!saving) showFeedback(dirty ? "Unsaved changes" : "All changes saved", "info");
}

function updateShortcutInstruction() {
  const hold = document.querySelector<HTMLInputElement>('[name="trigger-mode"]:checked')?.value === "hold";
  shortcutInstruction.textContent = hold ? "Hold to speak. Release to transcribe." : "Tap to start. Tap again to transcribe.";
}

function showHistoryEmpty(searching: boolean) {
  const empty = document.createElement("div");
  empty.className = "history-empty";
  const title = document.createElement("h2");
  title.textContent = searching ? "No matching entries" : "No transcriptions yet";
  const hint = document.createElement("p");
  hint.className = "hint";
  hint.textContent = searching ? "Try another word or clear the search." : `Use ${formatHotkey(currentConfig.dictate_hotkey)} to start dictating.`;
  empty.append(title, hint);
  historyEmpty.replaceChildren(empty);
}

async function loadHistory() {
  const request = ++historyRequest;
  const query = historySearch.value;
  historyList.setAttribute("aria-busy", "true");
  let entries: HistoryEntry[];
  try {
    entries = await invoke<HistoryEntry[]>("get_history", { query });
  } catch (err) {
    if (request === historyRequest) {
      historySummary.textContent = "Couldn’t load history.";
      showFeedback(`Couldn’t load history. ${err}`);
    }
    return;
  } finally {
    if (request === historyRequest) historyList.setAttribute("aria-busy", "false");
  }
  if (request !== historyRequest) return;
  historyList.replaceChildren();
  historyEmpty.replaceChildren();
  historyBrowser.hidden = entries.length === 0;
  historySummary.textContent = entries.length ? `${entries.length} ${entries.length === 1 ? "entry" : "entries"}` : "";
  if (!query.trim() || entries.length) historyClearBtn.disabled = entries.length === 0;
  if (entries.length === 0) {
    selectedHistoryId = undefined;
    showHistoryEmpty(Boolean(query.trim()));
    return;
  }

  function selectEntry(entry: HistoryEntry) {
    selectedHistoryId = entry.id;
    for (const option of historyList.querySelectorAll<HTMLButtonElement>(".history-entry")) {
      if (option.dataset.id === entry.id) option.setAttribute("aria-current", "true");
      else option.removeAttribute("aria-current");
    }
    renderHistoryDetail(entry);
  }

  for (const entry of entries) {
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.className = "history-entry";
    button.dataset.id = entry.id;
    button.setAttribute("aria-controls", "history-detail");
    const stamp = document.createElement("span");
    stamp.className = "hint";
    stamp.textContent = formatHistoryDate(entry.timestamp);
    const snippet = document.createElement("span");
    snippet.className = "history-entry-preview";
    snippet.dir = "auto";
    snippet.textContent = entry.text;
    button.append(stamp, snippet);
    button.onclick = () => selectEntry(entry);
    item.append(button);
    historyList.append(item);
  }
  selectEntry(entries.find((entry) => entry.id === selectedHistoryId) ?? entries[0]);
}

function formatHistoryDate(timestamp: string) {
  const date = new Date(timestamp.replace(" ", "T"));
  return Number.isNaN(date.getTime()) ? timestamp : historyDate.format(date);
}

function renderHistoryDetail(entry: HistoryEntry) {
    const meta = document.createElement("div");
    meta.className = "history-meta";

    const kind = document.createElement("span");
    kind.className = `kind-pill ${entry.kind}`;
    kind.textContent = entry.kind === "edit" ? "Voice edit" : "Dictation";

    const ts = document.createElement("time");
    ts.dateTime = entry.timestamp.replace(" ", "T");
    ts.textContent = formatHistoryDate(entry.timestamp);

    meta.append(kind, ts);

    if (entry.latency_ms > 0) {
      const lat = document.createElement("span");
      lat.className = "latency-pill";
      lat.textContent = `${entry.latency_ms} ms`;
      meta.appendChild(lat);
    }

    const copyBtn = document.createElement("button");
    copyBtn.className = "btn button-icon";
    copyBtn.append(makeIcon("copy"), "Copy");
    copyBtn.onclick = async () => {
      try {
        if (!await invoke<boolean>("copy_text", { text: entry.text })) {
          showFeedback("Couldn’t copy this transcription.");
          return;
        }
        copyBtn.textContent = "Copied!";
        setTimeout(() => copyBtn.replaceChildren(makeIcon("copy"), "Copy"), 1100);
      } catch (err) {
        showFeedback(String(err));
      }
    };

    const delBtn = document.createElement("button");
    delBtn.className = "btn danger";
    delBtn.textContent = "Delete";
    delBtn.setAttribute("aria-label", "Delete transcription");
    delBtn.onclick = async () => {
      try {
        delBtn.disabled = true;
        await invoke("delete_history_entry", { id: entry.id });
        await loadHistory();
        historySearch.focus();
      } catch (err) {
        showFeedback(String(err));
        delBtn.disabled = false;
      }
    };

    const actions = document.createElement("div");
    actions.className = "history-actions";
    actions.append(copyBtn, delBtn);

    const body = document.createElement("div");
    body.className = "history-text";
    body.dir = "auto";
    body.textContent = entry.text;

    historyDetail.replaceChildren(meta, body, actions);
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
    document.querySelector("#nav-updates")?.classList.remove("hidden");
    void initUpdates().catch((err) => showFeedback(`Couldn’t initialize updates. ${err}`));
  }
  platformBadge.textContent = platform.os_kind === "windows" ? "Windows" : platform.summary;
  platformBadge.title = `Settings file: ${cfgPath}`;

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
  updateShortcutInstruction();

  autoDetectCb.checked = cfg.auto_detect_selection;
  restoreClipCb.checked = cfg.restore_clipboard;
  apiKeyInput.value = cfg.gemini_api_key;
  modelInput.value = cfg.model_name;
  toneSelect.value = cfg.tone_mode;
  langPresetSelect.value = LANGUAGE_PRESETS[cfg.language_preset] !== undefined
    ? cfg.language_preset
    : "Custom";
  langPromptInput.value = cfg.language_instruction;
  if (cfg.input_device_name) {
    micSelect.append(new Option(cfg.input_device_name, cfg.input_device_name, true, true));
  }

  renderDictionary();
  savedSnapshot = JSON.stringify(collectConfig());
  updateSaveState();
  void populateMicrophones(cfg.input_device_name);

  document.querySelectorAll<HTMLButtonElement>(".tab").forEach((b) => {
    b.onclick = () => switchTab(b.dataset.tab || "general", true);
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
    toggleKeyBtn.setAttribute("aria-pressed", String(isPass));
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

  langPromptInput.oninput = () => {
    if (langPromptInput.value !== LANGUAGE_PRESETS[langPresetSelect.value]) {
      langPresetSelect.value = "Custom";
    }
  };

  content.addEventListener("input", (event) => {
    if (event.target instanceof HTMLElement && event.target.closest("#tab-general, #tab-ai")) {
      updateShortcutInstruction();
      updateSaveState();
    }
  });

  dictionaryForm.onsubmit = (event) => {
    event.preventDefault();
    addDictionaryTerm();
  };

  historySearch.oninput = () => {
    clearTimeout(historySearchTimer);
    historySearchTimer = window.setTimeout(() => void loadHistory(), 120);
  };
  historyClearBtn.onclick = () => {
    historyDialog.returnValue = "";
    historyDialog.showModal();
  };
  historyDialog.onclose = async () => {
    if (historyDialog.returnValue !== "clear") return;
    historyClearBtn.disabled = true;
    try {
      await invoke("clear_history");
      historySearch.value = "";
      await loadHistory();
      historySearch.focus();
      showFeedback("History cleared.", "ok");
    } catch (err) {
      showFeedback(String(err));
      historyClearBtn.disabled = false;
    }
  };

  saveBtn.onclick = async () => {
    if (saving || saveBtn.disabled) return;
    saving = true;
    updateSaveState();
    showFeedback("Saving…", "info");
    let error: string | undefined;
    try {
      await stopHotkeyRecording();
      const draft = collectConfig();
      await invoke("save_app_config", { newConfig: draft });
      savedSnapshot = JSON.stringify(draft);
    } catch (err) {
      error = `Save failed. ${err}`;
    } finally {
      saving = false;
      updateSaveState();
    }
    if (error) showFeedback(error);
  };

  window.addEventListener("keydown", (event) => {
    if (event.defaultPrevented || historyDialog.open || !(event.ctrlKey || event.metaKey)
      || event.key.toLowerCase() !== "s") return;
    event.preventDefault();
    saveBtn.click();
  });
  await listen<string>("open-tab", (e) => switchTab(e.payload));
  switchTab(await invoke<string>("get_settings_tab"));
  await listen("history-updated", () => {
    if (!document.querySelector<HTMLElement>("#tab-history")?.hidden) void loadHistory();
  });
}

void init().catch((err) => showFeedback(`Couldn’t load settings. ${err}`));
void initWindowControls().catch((err) => showFeedback(`Couldn’t load window controls. ${err}`));
