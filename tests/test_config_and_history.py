"""Unit tests for configuration persistence and transcription history."""

from __future__ import annotations

from pathlib import Path

from voxtype.core.config import AppConfig, load_config, save_config
from voxtype.core.history import HistoryStore


def test_config_roundtrip(tmp_path: Path) -> None:
    cfg_file = tmp_path / "config.json"
    cfg = AppConfig(
        gemini_api_key="test-key-123",
        model_name="gemini-2.5-flash",
        dictate_hotkey="ctrl+alt+space",
        edit_hotkey="ctrl+alt+e",
        trigger_mode="hold",
        auto_detect_selection=False,
        tone_mode="coding",
        custom_dictionary=["PySide6", "Kubernetes", "VoxType"],
    )
    save_config(cfg, config_path=cfg_file)
    loaded = load_config(config_path=cfg_file)

    assert loaded.gemini_api_key == "test-key-123"
    assert loaded.dictate_hotkey == "ctrl+alt+space"
    assert loaded.edit_hotkey == "ctrl+alt+e"
    assert loaded.trigger_mode == "hold"
    assert loaded.auto_detect_selection is False
    assert loaded.tone_mode == "coding"
    assert loaded.custom_dictionary == ["PySide6", "Kubernetes", "VoxType"]


def test_config_defaults_to_toggle_mode(tmp_path: Path) -> None:
    loaded = load_config(config_path=tmp_path / "missing.json")
    assert loaded.trigger_mode == "toggle"
    assert loaded.model_name == "gemini-2.5-flash"
    assert loaded.auto_detect_selection is True


def test_history_add_search_delete_clear(tmp_path: Path) -> None:
    store = HistoryStore(history_path=tmp_path / "history.json")
    assert store.list_entries() == []

    e1 = store.add("Hello world", kind="dictate", tone="natural")
    e2 = store.add("Refactored Python function", kind="edit", tone="coding", selected_source="def f(): pass")

    entries = store.list_entries()
    assert len(entries) == 2
    assert entries[0].id == e2.id  # Most recent first
    assert entries[1].id == e1.id

    assert len(store.list_entries(query="python")) == 1
    assert store.delete(e1.id) is True
    assert len(store.list_entries()) == 1

    # Reload from disk
    reloaded = HistoryStore(history_path=tmp_path / "history.json")
    assert len(reloaded.list_entries()) == 1
    assert reloaded.list_entries()[0].kind == "edit"

    reloaded.clear()
    assert reloaded.list_entries() == []
