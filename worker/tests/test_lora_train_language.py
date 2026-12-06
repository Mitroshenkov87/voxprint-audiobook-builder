"""The training language comes from the transcripts unless the config names one."""

from voxprint_audiobook_worker.lora_train import detect_language


def test_cyrillic_transcripts_are_russian() -> None:
    assert detect_language([{"text": "Здравствуйте! Это запись моего голоса."}]) == "russian"


def test_latin_transcripts_are_english() -> None:
    assert detect_language([{"text": "Hello! This is a recording of my voice."}]) == "english"


def test_mixed_text_follows_the_majority_and_empty_defaults_to_english() -> None:
    assert detect_language([{"text": "Нейросеть Qwen3-TTS читает книги вслух"}]) == "russian"
    assert detect_language([{"text": "12345"}]) == "english"


def test_language_names_and_codes() -> None:
    from voxprint_audiobook_worker.lora_train import language_code, qwen_language

    assert qwen_language("en") == "english" and qwen_language("RU") == "russian"
    assert qwen_language("english") == "english" and qwen_language("de") == "" and qwen_language(None) == ""
    assert language_code("english") == "en" and language_code("en") == "en"
    assert language_code("russian") == "ru" and language_code("") == "ru"
