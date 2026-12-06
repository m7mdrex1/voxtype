"""Gemini audio polishing & Speak-to-Edit engine via official google-genai SDK."""

from __future__ import annotations

from google import genai
from google.genai import types

from voxtype.core.config import AppConfig

TONE_INSTRUCTIONS: dict[str, str] = {
    "natural": (
        "Tone: Natural and conversational, yet crisp, clear, and well-punctuated. "
        "Preserve the speaker's authentic voice without sounding robotic."
    ),
    "professional": (
        "Tone: Polished, clear, and professional — suitable for business emails, "
        "Slack messages, and formal documents."
    ),
    "coding": (
        "Tone: Technical and developer-focused. Format code identifiers, CLI commands, "
        "file paths, API names, and technical jargon accurately with proper casing."
    ),
    "verbatim": (
        "Tone: Faithful transcription. Keep the speaker's exact wording as closely as "
        "possible, only fixing obvious punctuation and removing non-speech noise."
    ),
}


def build_dictation_system_prompt(config: AppConfig) -> str:
    """Build the system instruction for intelligent AI dictation polishing."""
    tone_rule = TONE_INSTRUCTIONS.get(config.tone_mode, TONE_INSTRUCTIONS["natural"])
    lang_rule = config.effective_language_instruction()

    dictionary_block = ""
    cleaned_terms = [t.strip() for t in config.custom_dictionary if t.strip()]
    if cleaned_terms:
        terms_joined = ", ".join(cleaned_terms)
        dictionary_block = (
            f"\n- Custom Dictionary (prioritize these exact spellings/casings when heard): "
            f"{terms_joined}"
        )

    return (
        "You are VoxType, an elite AI voice dictation editor. "
        "Your job is to listen to the user's speech audio and output ONLY the final, "
        "clean, ready-to-paste text.\n\n"
        "Core Rules:\n"
        f"- Language & Script: {lang_rule}\n"
        f"- {tone_rule}\n"
        "- Remove filler words, verbal tics, stutters, false starts, and accidental repetitions "
        "(in any language, e.g., 'um', 'uh', 'like', 'يعني', 'آآ').\n"
        "- Resolve mid-sentence self-corrections automatically: if the speaker changes their mind "
        "(e.g., 'meet at 5... actually make it 6' or 'send it to Ali, no wait, Omar'), "
        "output ONLY the final intended meaning.\n"
        "- Auto-format structure cleanly: apply accurate punctuation, paragraph breaks, and "
        "convert spoken lists ('first..., second...' or 'bullet point...') into clean Markdown "
        "bulleted or numbered lists when clearly intended.\n"
        f"{dictionary_block}\n"
        "- Strict Output Format: Output ONLY the final polished text. "
        "Do NOT add greetings, explanations, quotes around the output, or any commentary. "
        "If the audio contains no intelligible speech or only silence/noise, output an empty string."
    )


def build_voice_edit_system_prompt(config: AppConfig) -> str:
    """Build the system instruction for Speak-to-Edit mode (selected text + voice command)."""
    lang_rule = config.effective_language_instruction()
    tone_rule = TONE_INSTRUCTIONS.get(config.tone_mode, TONE_INSTRUCTIONS["natural"])

    dictionary_block = ""
    cleaned_terms = [t.strip() for t in config.custom_dictionary if t.strip()]
    if cleaned_terms:
        dictionary_block = (
            f"\n- Custom Dictionary (exact spellings): {', '.join(cleaned_terms)}"
        )

    return (
        "You are VoxType in Speak-to-Edit mode. "
        "The user has highlighted/selected a piece of text in their active application and "
        "spoken a voice instruction describing how to transform, rewrite, translate, summarize, "
        "fix, or edit that text.\n\n"
        "Core Rules:\n"
        "- Follow the user's spoken audio instruction precisely and apply it to the selected text.\n"
        f"- Language & Script guidance: {lang_rule}\n"
        f"- Default style if unspecified: {tone_rule}"
        f"{dictionary_block}\n"
        "- Strict Output Format: Output ONLY the final edited replacement text, ready to paste "
        "directly over the user's selection. Do NOT include explanations, preambles like "
        "'Here is the edited text:', or markdown code fences unless the selected text is code "
        "and the user asked for them."
    )


class GeminiVoiceEngine:
    """Wrapper around the official google-genai SDK for audio dictation and voice editing."""

    def __init__(self, config: AppConfig) -> None:
        self.config = config

    def _get_client(self) -> genai.Client:
        api_key = self.config.resolved_api_key()
        if not api_key:
            raise ValueError(
                "GEMINI_API_KEY is not set. Open VoxType Settings to add your API key."
            )
        return genai.Client(api_key=api_key)

    def polish_dictation(self, wav_bytes: bytes) -> str:
        """Send recorded WAV audio to Gemini 2.5 Flash and return polished text."""
        if not wav_bytes:
            return ""

        client = self._get_client()
        system_prompt = build_dictation_system_prompt(self.config)
        audio_part = types.Part.from_bytes(data=wav_bytes, mime_type="audio/wav")

        response = client.models.generate_content(
            model=self.config.model_name or "gemini-3.8-flash",
            contents=[
                audio_part,
                "Transcribe and polish this voice dictation according to your instructions.",
            ],
            config=types.GenerateContentConfig(
                system_instruction=system_prompt,
                temperature=0.2,
            ),
        )
        return (response.text or "").strip()

    def edit_selected_text(self, selected_text: str, wav_bytes: bytes) -> str:
        """Send selected text + spoken voice instruction to Gemini and return replacement text."""
        if not wav_bytes:
            return ""

        client = self._get_client()
        system_prompt = build_voice_edit_system_prompt(self.config)
        audio_part = types.Part.from_bytes(data=wav_bytes, mime_type="audio/wav")

        user_prompt = (
            "Here is the user's currently selected text:\n"
            "<selected_text>\n"
            f"{selected_text}\n"
            "</selected_text>\n\n"
            "Listen to the attached audio instruction and output ONLY the edited replacement text."
        )

        response = client.models.generate_content(
            model=self.config.model_name or "gemini-3.8-flash",
            contents=[audio_part, user_prompt],
            config=types.GenerateContentConfig(
                system_instruction=system_prompt,
                temperature=0.3,
            ),
        )
        return (response.text or "").strip()

    def list_available_models(self) -> list[str]:
        """Query the Gemini API for currently available generateContent Gemini models."""
        client = self._get_client()
        models: list[str] = []
        for m in client.models.list():
            name = getattr(m, "name", "") or ""
            short = name.removeprefix("models/")
            if not short.startswith("gemini-"):
                continue
            actions = getattr(m, "supported_actions", None) or []
            if actions and "generateContent" not in actions:
                continue
            if any(skip in short for skip in ("embedding", "imagen", "veo", "aqa")):
                continue
            models.append(short)
        models.sort(key=lambda s: (0 if "flash" in s else 1, s))
        return models

    def test_connection(self) -> tuple[bool, str]:
        """Verify that the configured GEMINI_API_KEY can reach Gemini."""
        try:
            client = self._get_client()
            model = self.config.model_name or "gemini-3.8-flash"
            resp = client.models.generate_content(
                model=model,
                contents="Reply with the single word OK.",
                config=types.GenerateContentConfig(max_output_tokens=8),
            )
            reply = (resp.text or "").strip()
            return True, f"Connected ({model}): {reply or 'OK'}"
        except Exception as exc:
            return False, str(exc)
