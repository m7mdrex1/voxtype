"""Full tabbed Settings & History GUI window for VoxType."""

from __future__ import annotations

import threading

from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtWidgets import (
    QApplication,
    QButtonGroup,
    QCheckBox,
    QComboBox,
    QFrame,
    QGroupBox,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QMainWindow,
    QMessageBox,
    QPlainTextEdit,
    QPushButton,
    QRadioButton,
    QScrollArea,
    QTabWidget,
    QVBoxLayout,
    QWidget,
)

from voxtype.core.audio import list_input_devices
from voxtype.core.config import (
    LANGUAGE_PRESETS,
    TONE_LABELS,
    AppConfig,
    get_config_path,
)
from voxtype.core.gemini_client import GeminiVoiceEngine
from voxtype.core.history import HistoryEntry, HistoryStore
from voxtype.core.platform_info import PlatformInfo
from voxtype.ui.hotkey_recorder import HotkeyRecorderWidget
from voxtype.ui.icons import create_app_icon
from voxtype.ui.styles import DARK_STYLESHEET


class SettingsWindow(QMainWindow):
    """Settings, Custom Dictionary, and Transcription History window."""

    config_saved = Signal(object)  # emits updated AppConfig
    hotkey_recording_changed = Signal(bool)
    _api_test_finished = Signal(bool, str)
    _models_fetched = Signal(bool, object)  # (ok, list[str] | str)

    def __init__(
        self,
        config: AppConfig,
        history: HistoryStore,
        platform_info: PlatformInfo,
        parent: QWidget | None = None,
    ) -> None:
        super().__init__(parent)
        self._config = config
        self._history = history
        self._platform = platform_info

        self.setWindowTitle("VoxType — Settings & History")
        self.setWindowIcon(create_app_icon("idle"))
        self.resize(700, 620)
        self.setMinimumSize(600, 520)
        self.setStyleSheet(DARK_STYLESHEET)

        self._api_test_finished.connect(self._on_api_test_result)
        self._models_fetched.connect(self._on_models_fetched)

        root = QWidget()
        self.setCentralWidget(root)
        main_layout = QVBoxLayout(root)
        main_layout.setContentsMargins(18, 16, 18, 16)
        main_layout.setSpacing(12)

        # Header
        header_row = QHBoxLayout()
        title_col = QVBoxLayout()
        title_col.setSpacing(2)
        title_lbl = QLabel("VoxType")
        title_lbl.setProperty("role", "title")
        subtitle_lbl = QLabel(
            "AI Voice Dictation & Speak-to-Edit powered by Google Gemini"
        )
        subtitle_lbl.setProperty("role", "muted")
        title_col.addWidget(title_lbl)
        title_col.addWidget(subtitle_lbl)
        header_row.addLayout(title_col, 1)

        env_badge = QLabel(self._platform.summary)
        env_badge.setStyleSheet(
            "background-color: #181C26; border: 1px solid #2A3142; "
            "border-radius: 12px; padding: 4px 10px; color: #A5B4FC; font-size: 11px;"
        )
        header_row.addWidget(env_badge, 0, Qt.AlignmentFlag.AlignTop)
        main_layout.addLayout(header_row)

        # Tabs (escape & as && so Qt renders literal ampersands instead of mnemonics)
        self._tabs = QTabWidget()
        self._tabs.addTab(self._build_general_tab(), "General && Hotkeys")
        self._tabs.addTab(self._build_ai_tab(), "AI && Language")
        self._tabs.addTab(self._build_dictionary_tab(), "Custom Dictionary")
        self._tabs.addTab(self._build_history_tab(), "History")
        main_layout.addWidget(self._tabs, 1)

        # Footer action bar
        footer = QHBoxLayout()
        self._save_status = QLabel(f"Config: {get_config_path()}")
        self._save_status.setProperty("role", "muted")
        footer.addWidget(self._save_status, 1)

        self._save_btn = QPushButton("Save Settings")
        self._save_btn.setProperty("variant", "primary")
        self._save_btn.setCursor(Qt.CursorShape.PointingHandCursor)
        self._save_btn.clicked.connect(self._on_save_clicked)
        footer.addWidget(self._save_btn)
        main_layout.addLayout(footer)

        self.load_from_config(self._config)
        self.refresh_history()

    def open_tab(self, index: int) -> None:
        self._tabs.setCurrentIndex(index)
        if index == 3:
            self.refresh_history()
        self.show()
        self.raise_()
        self.activateWindow()

    def closeEvent(self, event: object) -> None:
        # Hide to system tray instead of quitting the application
        event.ignore()  # type: ignore[attr-defined]
        self.hide()

    # ------------------------------------------------------------------
    # Tab 1: General & Hotkeys
    # ------------------------------------------------------------------
    def _build_general_tab(self) -> QWidget:
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(12)

        # Hotkeys group
        hk_group = QGroupBox("Global Hotkeys")
        hk_layout = QVBoxLayout(hk_group)
        hk_layout.setSpacing(10)

        row1 = QHBoxLayout()
        lbl1 = QLabel("Dictation Hotkey:")
        lbl1.setFixedWidth(150)
        self._dictate_recorder = HotkeyRecorderWidget(self._config.dictate_hotkey)
        self._dictate_recorder.recording_state_changed.connect(
            self.hotkey_recording_changed.emit
        )
        row1.addWidget(lbl1)
        row1.addWidget(self._dictate_recorder, 1)
        hk_layout.addLayout(row1)

        row2 = QHBoxLayout()
        lbl2 = QLabel("Voice Edit Hotkey:")
        lbl2.setFixedWidth(150)
        self._edit_recorder = HotkeyRecorderWidget(self._config.edit_hotkey)
        self._edit_recorder.recording_state_changed.connect(
            self.hotkey_recording_changed.emit
        )
        row2.addWidget(lbl2)
        row2.addWidget(self._edit_recorder, 1)
        hk_layout.addLayout(row2)

        hint = QLabel(
            "Tip: Press Esc anytime while recording to cancel without pasting."
        )
        hint.setProperty("role", "muted")
        hk_layout.addWidget(hint)
        layout.addWidget(hk_group)

        # Trigger Mode group
        mode_group = QGroupBox("Trigger Mode")
        mode_layout = QVBoxLayout(mode_group)
        mode_layout.setSpacing(8)

        self._mode_group = QButtonGroup(self)
        self._toggle_radio = QRadioButton(
            "Toggle Mode (Default) — Press once to start recording, press again to stop & paste"
        )
        self._hold_radio = QRadioButton(
            "Hold-to-Talk Mode — Hold hotkey while speaking, release to stop & paste"
        )
        self._mode_group.addButton(self._toggle_radio)
        self._mode_group.addButton(self._hold_radio)
        mode_layout.addWidget(self._toggle_radio)
        mode_layout.addWidget(self._hold_radio)
        layout.addWidget(mode_group)

        # Behavior & Microphone group
        beh_group = QGroupBox("Speak-to-Edit && Audio")
        beh_layout = QVBoxLayout(beh_group)
        beh_layout.setSpacing(10)

        self._auto_edit_cb = QCheckBox(
            "Auto-detect selected text on Dictation hotkey (automatically enters Speak-to-Edit)"
        )
        self._restore_clip_cb = QCheckBox(
            "Restore previous clipboard contents after auto-pasting"
        )
        beh_layout.addWidget(self._auto_edit_cb)
        beh_layout.addWidget(self._restore_clip_cb)

        mic_row = QHBoxLayout()
        mic_lbl = QLabel("Microphone:")
        mic_lbl.setFixedWidth(100)
        self._mic_combo = QComboBox()
        refresh_mic_btn = QPushButton("Refresh")
        refresh_mic_btn.clicked.connect(self._populate_microphones)
        mic_row.addWidget(mic_lbl)
        mic_row.addWidget(self._mic_combo, 1)
        mic_row.addWidget(refresh_mic_btn)
        beh_layout.addLayout(mic_row)

        missing = self._platform.missing_linux_tools()
        if missing:
            warn = QLabel(
                f"Linux helper tools recommended for auto-paste: {', '.join(missing)}"
            )
            warn.setStyleSheet("color: #FBBF24; font-size: 12px;")
            warn.setWordWrap(True)
            beh_layout.addWidget(warn)

        layout.addWidget(beh_group)
        layout.addStretch(1)
        return page

    # ------------------------------------------------------------------
    # Tab 2: AI & Language
    # ------------------------------------------------------------------
    def _build_ai_tab(self) -> QWidget:
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(12)

        # API Key group
        api_group = QGroupBox("Gemini API Configuration")
        api_layout = QVBoxLayout(api_group)
        api_layout.setSpacing(10)

        key_row = QHBoxLayout()
        key_lbl = QLabel("GEMINI_API_KEY:")
        key_lbl.setFixedWidth(120)
        self._api_key_edit = QLineEdit()
        self._api_key_edit.setEchoMode(QLineEdit.EchoMode.Password)
        self._api_key_edit.setPlaceholderText("Paste your Gemini API key (or set in .env)")

        self._show_key_btn = QPushButton("Show")
        self._show_key_btn.setFixedWidth(64)
        self._show_key_btn.clicked.connect(self._toggle_key_visibility)

        self._test_key_btn = QPushButton("Test Key")
        self._test_key_btn.setFixedWidth(84)
        self._test_key_btn.clicked.connect(self._on_test_api_key)

        key_row.addWidget(key_lbl)
        key_row.addWidget(self._api_key_edit, 1)
        key_row.addWidget(self._show_key_btn)
        key_row.addWidget(self._test_key_btn)
        api_layout.addLayout(key_row)

        self._api_status_lbl = QLabel("")
        self._api_status_lbl.setProperty("role", "muted")
        self._api_status_lbl.setWordWrap(True)
        api_layout.addWidget(self._api_status_lbl)

        model_row = QHBoxLayout()
        model_lbl = QLabel("Gemini Model:")
        model_lbl.setFixedWidth(120)
        self._model_combo = QComboBox()
        self._model_combo.setEditable(True)
        self._model_combo.addItems(
            ["gemini-3.8-flash", "gemini-3.5-flash-lite", "gemini-2.5-flash"]
        )
        self._fetch_models_btn = QPushButton("Fetch Models")
        self._fetch_models_btn.setFixedWidth(108)
        self._fetch_models_btn.clicked.connect(self._on_fetch_models)
        model_row.addWidget(model_lbl)
        model_row.addWidget(self._model_combo, 1)
        model_row.addWidget(self._fetch_models_btn)
        api_layout.addLayout(model_row)
        layout.addWidget(api_group)

        # Tone & Language group
        style_group = QGroupBox("Polishing Tone && Multilingual Prompt")
        style_layout = QVBoxLayout(style_group)
        style_layout.setSpacing(10)

        tone_row = QHBoxLayout()
        tone_lbl = QLabel("Mode / Tone:")
        tone_lbl.setFixedWidth(120)
        self._tone_combo = QComboBox()
        for key, label in TONE_LABELS.items():
            self._tone_combo.addItem(label, key)
        tone_row.addWidget(tone_lbl)
        tone_row.addWidget(self._tone_combo, 1)
        style_layout.addLayout(tone_row)

        preset_row = QHBoxLayout()
        preset_lbl = QLabel("Language Preset:")
        preset_lbl.setFixedWidth(120)
        self._lang_preset_combo = QComboBox()
        for preset_name in LANGUAGE_PRESETS:
            self._lang_preset_combo.addItem(preset_name)
        self._lang_preset_combo.currentTextChanged.connect(self._on_language_preset_changed)
        preset_row.addWidget(preset_lbl)
        preset_row.addWidget(self._lang_preset_combo, 1)
        style_layout.addLayout(preset_row)

        lang_prompt_lbl = QLabel("Language & Script Instructions (customizable for any language):")
        lang_prompt_lbl.setProperty("role", "muted")
        style_layout.addWidget(lang_prompt_lbl)

        self._lang_prompt_edit = QPlainTextEdit()
        self._lang_prompt_edit.setFixedHeight(90)
        style_layout.addWidget(self._lang_prompt_edit)

        layout.addWidget(style_group)
        layout.addStretch(1)
        return page

    # ------------------------------------------------------------------
    # Tab 3: Custom Dictionary
    # ------------------------------------------------------------------
    def _build_dictionary_tab(self) -> QWidget:
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(10)

        desc = QLabel(
            "Add names, technical terms, acronyms, or domain jargon so Gemini always spells "
            "and capitalizes them accurately (e.g., PySide6, Kubernetes, FastAPI, your name)."
        )
        desc.setWordWrap(True)
        desc.setProperty("role", "muted")
        layout.addWidget(desc)

        add_row = QHBoxLayout()
        self._dict_input = QLineEdit()
        self._dict_input.setPlaceholderText("Type a term or name and press Enter…")
        self._dict_input.returnPressed.connect(self._on_add_dict_term)
        add_btn = QPushButton("Add Term")
        add_btn.setProperty("variant", "primary")
        add_btn.clicked.connect(self._on_add_dict_term)
        add_row.addWidget(self._dict_input, 1)
        add_row.addWidget(add_btn)
        layout.addLayout(add_row)

        self._dict_list = QListWidget()
        self._dict_list.setSelectionMode(QListWidget.SelectionMode.ExtendedSelection)
        layout.addWidget(self._dict_list, 1)

        btn_row = QHBoxLayout()
        remove_btn = QPushButton("Remove Selected")
        remove_btn.clicked.connect(self._on_remove_dict_terms)
        clear_btn = QPushButton("Clear Dictionary")
        clear_btn.setProperty("variant", "danger")
        clear_btn.clicked.connect(self._dict_list.clear)
        btn_row.addWidget(remove_btn)
        btn_row.addStretch(1)
        btn_row.addWidget(clear_btn)
        layout.addLayout(btn_row)
        return page

    # ------------------------------------------------------------------
    # Tab 4: History
    # ------------------------------------------------------------------
    def _build_history_tab(self) -> QWidget:
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(10)

        top_row = QHBoxLayout()
        self._history_search = QLineEdit()
        self._history_search.setPlaceholderText("Search transcription history…")
        self._history_search.textChanged.connect(lambda _: self.refresh_history())
        clear_hist_btn = QPushButton("Clear All")
        clear_hist_btn.setProperty("variant", "danger")
        clear_hist_btn.clicked.connect(self._on_clear_history)
        top_row.addWidget(self._history_search, 1)
        top_row.addWidget(clear_hist_btn)
        layout.addLayout(top_row)

        self._history_scroll = QScrollArea()
        self._history_scroll.setWidgetResizable(True)
        self._history_container = QWidget()
        self._history_cards_layout = QVBoxLayout(self._history_container)
        self._history_cards_layout.setContentsMargins(2, 2, 6, 2)
        self._history_cards_layout.setSpacing(8)
        self._history_scroll.setWidget(self._history_container)
        layout.addWidget(self._history_scroll, 1)
        return page

    def refresh_history(self) -> None:
        while self._history_cards_layout.count():
            item = self._history_cards_layout.takeAt(0)
            w = item.widget()
            if w is not None:
                w.deleteLater()

        query = self._history_search.text() if hasattr(self, "_history_search") else ""
        entries = self._history.list_entries(query=query)

        if not entries:
            empty = QLabel("No transcriptions yet. Press your dictation hotkey to get started!")
            empty.setProperty("role", "muted")
            empty.setAlignment(Qt.AlignmentFlag.AlignCenter)
            empty.setContentsMargins(0, 40, 0, 40)
            self._history_cards_layout.addWidget(empty)
        else:
            for entry in entries:
                self._history_cards_layout.addWidget(self._make_history_card(entry))

        self._history_cards_layout.addStretch(1)

    def _make_history_card(self, entry: HistoryEntry) -> QFrame:
        card = QFrame()
        card.setProperty("card", "history")
        vbox = QVBoxLayout(card)
        vbox.setContentsMargins(12, 10, 12, 10)
        vbox.setSpacing(6)

        meta_row = QHBoxLayout()
        badge_text = "Voice Edit" if entry.kind == "edit" else "Dictate"
        badge_bg = "#3B1D6E" if entry.kind == "edit" else "#1E293B"
        badge_fg = "#C4B5FD" if entry.kind == "edit" else "#93C5FD"
        badge = QLabel(badge_text)
        badge.setStyleSheet(
            f"background-color: {badge_bg}; color: {badge_fg}; "
            "border-radius: 6px; padding: 2px 8px; font-size: 11px; font-weight: 600;"
        )
        ts = QLabel(f"{entry.timestamp}  •  {TONE_LABELS.get(entry.tone, entry.tone)}")
        ts.setProperty("role", "muted")

        copy_btn = QPushButton("Copy")
        copy_btn.setFixedWidth(74)
        copy_btn.setCursor(Qt.CursorShape.PointingHandCursor)

        def _copy(btn: QPushButton = copy_btn, txt: str = entry.text) -> None:
            QApplication.clipboard().setText(txt)
            btn.setText("Copied!")
            QTimer.singleShot(1200, lambda: btn.setText("Copy"))

        copy_btn.clicked.connect(_copy)

        del_btn = QPushButton("×")
        del_btn.setFixedWidth(30)
        del_btn.setToolTip("Delete entry")
        del_btn.clicked.connect(lambda _=False, eid=entry.id: self._delete_history_entry(eid))

        meta_row.addWidget(badge)
        meta_row.addWidget(ts, 1)
        meta_row.addWidget(copy_btn)
        meta_row.addWidget(del_btn)
        vbox.addLayout(meta_row)

        text_lbl = QLabel(entry.text)
        text_lbl.setWordWrap(True)
        text_lbl.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
        text_lbl.setStyleSheet("color: #F3F4F6; font-size: 13px; padding-top: 2px;")
        vbox.addWidget(text_lbl)
        return card

    def _delete_history_entry(self, entry_id: str) -> None:
        self._history.delete(entry_id)
        self.refresh_history()

    def _on_clear_history(self) -> None:
        reply = QMessageBox.question(
            self,
            "Clear History",
            "Delete all saved transcription history?",
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
        )
        if reply == QMessageBox.StandardButton.Yes:
            self._history.clear()
            self.refresh_history()

    # ------------------------------------------------------------------
    # Data Binding & Actions
    # ------------------------------------------------------------------
    def _populate_microphones(self) -> None:
        current_data = self._mic_combo.currentData()
        self._mic_combo.clear()
        self._mic_combo.addItem("System Default Microphone", None)
        for dev in list_input_devices():
            self._mic_combo.addItem(f"[{dev.index}] {dev.name}", dev.index)
        if current_data is not None:
            idx = self._mic_combo.findData(current_data)
            if idx >= 0:
                self._mic_combo.setCurrentIndex(idx)

    def load_from_config(self, cfg: AppConfig) -> None:
        self._config = cfg
        self._dictate_recorder.set_hotkey(cfg.dictate_hotkey)
        self._edit_recorder.set_hotkey(cfg.edit_hotkey)

        if cfg.trigger_mode == "hold":
            self._hold_radio.setChecked(True)
        else:
            self._toggle_radio.setChecked(True)

        self._auto_edit_cb.setChecked(cfg.auto_detect_selection)
        self._restore_clip_cb.setChecked(cfg.restore_clipboard)

        self._populate_microphones()
        if cfg.input_device_index is not None:
            idx = self._mic_combo.findData(cfg.input_device_index)
            if idx >= 0:
                self._mic_combo.setCurrentIndex(idx)

        self._api_key_edit.setText(cfg.gemini_api_key)
        self._model_combo.setCurrentText(cfg.model_name or "gemini-3.8-flash")

        tone_idx = self._tone_combo.findData(cfg.tone_mode)
        if tone_idx >= 0:
            self._tone_combo.setCurrentIndex(tone_idx)

        self._lang_preset_combo.blockSignals(True)
        preset_idx = self._lang_preset_combo.findText(cfg.language_preset)
        self._lang_preset_combo.setCurrentIndex(preset_idx if preset_idx >= 0 else 0)
        self._lang_preset_combo.blockSignals(False)
        self._lang_prompt_edit.setPlainText(cfg.effective_language_instruction())

        self._dict_list.clear()
        for term in cfg.custom_dictionary:
            if term.strip():
                self._dict_list.addItem(term.strip())

    def _collect_config(self) -> AppConfig:
        terms = [
            self._dict_list.item(i).text().strip()
            for i in range(self._dict_list.count())
            if self._dict_list.item(i).text().strip()
        ]
        return AppConfig(
            gemini_api_key=self._api_key_edit.text().strip(),
            model_name=self._model_combo.currentText().strip() or "gemini-3.8-flash",
            dictate_hotkey=self._dictate_recorder.hotkey() or "ctrl+shift+space",
            edit_hotkey=self._edit_recorder.hotkey() or "ctrl+shift+e",
            trigger_mode="hold" if self._hold_radio.isChecked() else "toggle",
            auto_detect_selection=self._auto_edit_cb.isChecked(),
            input_device_index=self._mic_combo.currentData(),
            restore_clipboard=self._restore_clip_cb.isChecked(),
            tone_mode=self._tone_combo.currentData() or "natural",
            language_preset=self._lang_preset_combo.currentText(),
            language_instruction=self._lang_prompt_edit.toPlainText().strip(),
            custom_dictionary=terms,
        )

    def _on_save_clicked(self) -> None:
        new_cfg = self._collect_config()
        self._config = new_cfg
        self.config_saved.emit(new_cfg)
        self._save_btn.setText("Saved!")
        QTimer.singleShot(1400, lambda: self._save_btn.setText("Save Settings"))

    def _toggle_key_visibility(self) -> None:
        if self._api_key_edit.echoMode() == QLineEdit.EchoMode.Password:
            self._api_key_edit.setEchoMode(QLineEdit.EchoMode.Normal)
            self._show_key_btn.setText("Hide")
        else:
            self._api_key_edit.setEchoMode(QLineEdit.EchoMode.Password)
            self._show_key_btn.setText("Show")

    def _on_test_api_key(self) -> None:
        cfg = self._collect_config()
        self._test_key_btn.setEnabled(False)
        self._api_status_lbl.setText("Testing Gemini API connection…")
        self._api_status_lbl.setStyleSheet("color: #93C5FD; font-size: 12px;")

        def _worker() -> None:
            engine = GeminiVoiceEngine(cfg)
            ok, msg = engine.test_connection()
            self._api_test_finished.emit(ok, msg)

        threading.Thread(target=_worker, daemon=True).start()

    def _on_api_test_result(self, ok: bool, msg: str) -> None:
        self._test_key_btn.setEnabled(True)
        color = "#34D399" if ok else "#F87171"
        self._api_status_lbl.setStyleSheet(f"color: {color}; font-size: 12px;")
        self._api_status_lbl.setText(msg)

    def _on_fetch_models(self) -> None:
        cfg = self._collect_config()
        self._fetch_models_btn.setEnabled(False)
        self._api_status_lbl.setStyleSheet("color: #93C5FD; font-size: 12px;")
        self._api_status_lbl.setText("Fetching available Gemini models…")

        def _worker() -> None:
            try:
                engine = GeminiVoiceEngine(cfg)
                models = engine.list_available_models()
                self._models_fetched.emit(True, models)
            except Exception as exc:
                self._models_fetched.emit(False, str(exc))

        threading.Thread(target=_worker, daemon=True).start()

    def _on_models_fetched(self, ok: bool, payload: object) -> None:
        self._fetch_models_btn.setEnabled(True)
        if not ok:
            self._api_status_lbl.setStyleSheet("color: #F87171; font-size: 12px;")
            self._api_status_lbl.setText(f"Could not fetch models: {payload}")
            return

        models = list(payload) if isinstance(payload, list) else []
        if not models:
            self._api_status_lbl.setStyleSheet("color: #FBBF24; font-size: 12px;")
            self._api_status_lbl.setText("No Gemini generateContent models returned.")
            return

        current = self._model_combo.currentText().strip()
        self._model_combo.clear()
        self._model_combo.addItems(models)
        if current in models:
            self._model_combo.setCurrentText(current)
        else:
            self._model_combo.setCurrentIndex(0)

        self._api_status_lbl.setStyleSheet("color: #34D399; font-size: 12px;")
        self._api_status_lbl.setText(
            f"Loaded {len(models)} available models. Selected: {self._model_combo.currentText()}"
        )

    def _on_language_preset_changed(self, preset_name: str) -> None:
        prompt = LANGUAGE_PRESETS.get(preset_name, "")
        if prompt:
            self._lang_prompt_edit.setPlainText(prompt)

    def _on_add_dict_term(self) -> None:
        term = self._dict_input.text().strip()
        if not term:
            return
        existing = {
            self._dict_list.item(i).text().lower()
            for i in range(self._dict_list.count())
        }
        if term.lower() not in existing:
            self._dict_list.addItem(term)
        self._dict_input.clear()

    def _on_remove_dict_terms(self) -> None:
        for item in self._dict_list.selectedItems():
            self._dict_list.takeItem(self._dict_list.row(item))
