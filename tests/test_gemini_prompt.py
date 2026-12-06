"""Unit tests for Gemini dictation and Speak-to-Edit system prompts."""

from __future__ import annotations

from voxtype.core.config import AppConfig
from voxtype.core.gemini_client import (
    build_dictation_system_prompt,
    build_voice_edit_system_prompt,
)


def test_dictation_prompt_includes_multilingual_cleanup_and_dictionary() -> None:
    cfg = AppConfig(
        tone_mode="coding",
        custom_dictionary=["FastAPI", "PySide6", "Baghdad"],
    )
    prompt = build_dictation_system_prompt(cfg)

    assert "Arabic" in prompt
    assert "English" in prompt
    assert "filler" in prompt.lower()
    assert "self-corrections" in prompt.lower()
    assert "FastAPI, PySide6, Baghdad" in prompt
    assert "ONLY the final polished text" in prompt


def test_voice_edit_prompt_includes_edit_instructions() -> None:
    cfg = AppConfig(tone_mode="professional", custom_dictionary=["VoxType"])
    prompt = build_voice_edit_system_prompt(cfg)

    assert "Speak-to-Edit" in prompt
    assert "VoxType" in prompt
    assert "ONLY the final edited replacement text" in prompt
