# VOXPrint AI Audiobook Builder

Offline audiobook narration for TXT, FB2 and EPUB books. Rust app (UI on storytold/craft-libs), a full CLI, and a
separate Python model worker (Qwen3-TTS). Models come only through VOXPrint MDL into the suite's shared store.

> [!NOTE]
> **First release (0.1.0).** This is the initial release, so some rough edges are to be expected. Feedback and bug
> reports are very welcome: please [open an issue](https://github.com/Mitroshenkov87/voxprint-audiobook-builder/issues).

- Program guide: [English](docs/guide/PROGRAM-GUIDE.en.md) · [Русский](docs/guide/PROGRAM-GUIDE.ru.md)
- Train your own voice (recording and training): [English](docs/guide/TRAINING-GUIDE.en.md) · [Русский](docs/guide/TRAINING-GUIDE.ru.md)
- Build and run: [docs/rust/USAGE.md](docs/rust/USAGE.md)
- Design, CLI protocol and worker protocol: [docs/rust/DESIGN.md](docs/rust/DESIGN.md)
- Reading scripts for voice training (RU/EN, PDFs, recording tips): [docs/recording-scripts/](docs/recording-scripts/README.md)

## See it work

**Narrate a book** (dark theme, English interface; the long wait is sped up, the voice is real):

<video controls preload="metadata" width="720" poster="docs/media/demo-poster.jpg">
  <source src="docs/media/demo.mp4" type="video/mp4">
  <source src="docs/media/demo.webm" type="video/webm">
  <a href="docs/media/demo.mp4"><img src="docs/media/demo-poster.jpg" width="720" alt="Demo: narrating a book. Click to play."></a>
</video>

**Train your own voice** and hear it read Russian:

<video controls preload="metadata" width="720" poster="docs/media/train-poster.jpg">
  <source src="docs/media/train.mp4" type="video/mp4">
  <source src="docs/media/train.webm" type="video/webm">
  <a href="docs/media/train.mp4"><img src="docs/media/train-poster.jpg" width="720" alt="Demo: training your own voice. Click to play."></a>
</video>

If the video does not play in your browser, the poster above links to the MP4 file.

![The Book page, narrated](docs/media/book-narrated.jpg)

More screenshots are in the guides below. Dark is the default look; a light theme is an option in Settings.

Ready voices (no training needed): 12 voices, CC0-1.0, trained on public-domain LibriVox readings. Each reads at
its reader's natural pace, measured on a narrated news text:

| Voice | Language | Gender | Natural pace | Reader (LibriVox) |
|---|---|---|---|---|
| Seremet | Russian | male | medium (~738 chars/min) | Victor Seremet |
| Chulsky | Russian | male | medium (~741 chars/min) | Mark Chulsky |
| Tovarisch | Russian | male | brisk (~852 chars/min) | tovarisch |
| Ponomarenko | Russian | female | medium (~754 chars/min) | Hanna Ponomarenko |
| Solokha | Russian | female | medium (~758 chars/min) | Anastasiia Solokha |
| Xenium | Russian | female | brisk (~856 chars/min) | Xenium5 |
| Chenevert | English | male | medium (~138 words/min) | Phil Chenevert |
| Gurzynski | English | male | brisk (~164 words/min) | Dan Gurzynski |
| Tucker | English | male | brisk (~187 words/min) | Ben Tucker |
| Neilson | English | female | calm (~131 words/min) | Lynda Marie Neilson |
| Carlyle | English | female | medium (~145 words/min) | Rosslyn Carlyle |
| Smallheer | English | female | brisk (~181 words/min) | J. M. Smallheer |

From [voxprint-voices-ru](https://huggingface.co/Mitroshenkov87/voxprint-voices-ru) and
[voxprint-voices-en](https://huggingface.co/Mitroshenkov87/voxprint-voices-en).

## Planned, not implemented yet

- **Voice speed modes** (for example unhurried / calm / brisk). The narration model (Qwen3-TTS) has no rate control
  and keeps every voice near its own natural pace, so modes that only stretch audio or add pauses would sound wrong.
  They may come with a future model that can control the reading rate.
- **Finer voice settings.**

### В планах (пока не реализовано)

- **Режимы скорости голоса** (например, неспешно / спокойно / бодро). У модели озвучки (Qwen3-TTS) нет управления
  темпом: каждый голос читает в естественном темпе своего чтеца. Растягивать звук или вставлять паузы мы не хотим,
  это звучит неестественно. Режимы появятся с моделью, которая умеет управлять скоростью чтения.
- **Более тонкие настройки голоса.**

## Licence

The program's own code is [Apache License 2.0](LICENSE). Copyright 2026 Aleksandr Mitroshenkov.

Third-party software, models and voices have their own licences — they are not all Apache-2.0.
See [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and in the app:
Help > Licences.


## ☕ Support the Project

Donations (TRON TRC-20, USDT or TRX): `TYveZBXaSpM4FEHa6iGrc7A6zuLfS4z3x6`
Send only via the TRON (TRC-20) network; other networks lose funds permanently.
