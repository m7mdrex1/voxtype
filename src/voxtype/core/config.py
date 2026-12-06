"""Application configuration, secure local storage, and environment loading."""

from __future__ import annotations

import json
import os
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Literal

from dotenv import load_dotenv
from platformdirs import user_config_dir, user_data_dir

TriggerMode = Literal["toggle", "hold"]
ToneMode = Literal["natural", "professional", "coding", "verbatim"]

LANGUAGE_PRESETS: dict[str, str] = {
    "Multilingual (Arabic / Iraqi + English Tech)": (
        "Support multilingual speech naturally, including Arabic (including Iraqi Arabic) "
        "mixed with English technical terms. Keep English words, frameworks, libraries, "
        "and technical terms in English script, and keep Arabic words in clean Arabic script."
    ),
    "Auto-Detect (Any Language)": (
        "Automatically detect the spoken language(s) and preserve natural code-switching "
        "in each language's native script."
    ),
    "English Only": (
        "Transcribe and polish strictly in natural, fluent English."
    ),
    "Arabic (Modern Standard / Clean)": (
        "Transcribe and polish in clean, natural Arabic while keeping English technical "
        "terms, acronyms, and proper nouns in English script."
    ),
    "Custom": "",
}

TONE_LABELS: dict[str, str] = {
    "natural": "Natural / Casual",
    "professional": "Professional",
    "coding": "Coding / Technical",
    "verbatim": "Verbatim (Minimal Edits)",
}

APP_NAME = "VoxType"


def get_config_dir() -> Path:
    """Return the platform-appropriate user config directory (outside the git repo)."""
    path = Path(user_config_dir(APP_NAME, appauthor=False))
    path.mkdir(parents=True, exist_ok=True)
    return path


def get_data_dir() -> Path:
    """Return the platform-appropriate user data directory for local history logs."""
    path = Path(user_data_dir(APP_NAME, appauthor=False))
    path.mkdir(parents=True, exist_ok=True)
    return path


def get_config_path() -> Path:
    return get_config_dir() / "config.json"


@dataclass
class AppConfig:
    """Persisted user configuration for VoxType."""

    gemini_api_key: str = ""
    model_name: str = "gemini-3.8-flash"

    # Global Hotkeys (normalized lowercase combo strings, e.g. "ctrl+shift+space")
    dictate_hotkey: str = "ctrl+shift+space"
    edit_hotkey: str = "ctrl+shift+e"
    trigger_mode: TriggerMode = "toggle"  # "toggle" (default) or "hold"

    # Speak-to-Edit behavior
    auto_detect_selection: bool = True

    # Audio & Clipboard
    input_device_index: int | None = None  # None = System Default
    restore_clipboard: bool = True

    # AI Polishing & Language
    tone_mode: ToneMode = "natural"
    language_preset: str = "Multilingual (Arabic / Iraqi + English Tech)"
    language_instruction: str = LANGUAGE_PRESETS[
        "Multilingual (Arabic / Iraqi + English Tech)"
    ]
    custom_dictionary: list[str] = field(default_factory=list)

    def resolved_api_key(self) -> str:
        """Return API key from saved config, falling back to GEMINI_API_KEY env var."""
        if self.gemini_api_key.strip():
            return self.gemini_api_key.strip()
        return os.environ.get("GEMINI_API_KEY", "").strip()

    def effective_language_instruction(self) -> str:
        """Return the active language instruction string."""
        if self.language_instruction.strip():
            return self.language_instruction.strip()
        return LANGUAGE_PRESETS.get(
            self.language_preset,
            LANGUAGE_PRESETS["Auto-Detect (Any Language)"],
        )


def load_config(config_path: Path | None = None) -> AppConfig:
    """Load .env (if present) and merge with persisted JSON config."""
    # Load local .env if present in working directory (does not override existing env vars)
    load_dotenv(override=False)

    path = config_path or get_config_path()
    if not path.exists():
        cfg = AppConfig()
        # Pre-populate from environment if available (not written until user saves)
        return cfg

    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(raw, dict):
            return AppConfig()
    except (OSError, json.JSONDecodeError):
        return AppConfig()

    defaults = asdict(AppConfig())
    filtered = {k: v for k, v in raw.items() if k in defaults}

    # Validate literal fields defensively
    if filtered.get("trigger_mode") not in ("toggle", "hold"):
        filtered["trigger_mode"] = "toggle"
    if filtered.get("tone_mode") not in TONE_LABELS:
        filtered["tone_mode"] = "natural"
    if not isinstance(filtered.get("custom_dictionary", []), list):
        filtered["custom_dictionary"] = []

    return AppConfig(**filtered)


def save_config(config: AppConfig, config_path: Path | None = None) -> Path:
    """Save configuration to local user config JSON with restrictive permissions on POSIX."""
    path = config_path or get_config_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = json.dumps(asdict(config), indent=2, ensure_ascii=False)
    path.write_text(payload, encoding="utf-8")

    # Restrict file permissions to owner-only on POSIX systems since it may store an API key
    if os.name != "nt":
        try:
            os.chmod(path, 0o600)
        except OSError:
            pass

    return path
