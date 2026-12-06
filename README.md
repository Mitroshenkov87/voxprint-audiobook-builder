# VOXPrint AI Audiobook Builder

Offline audiobook narration for TXT, FB2 and EPUB books. Rust app (UI on storytold/craft-libs), a full CLI, and a
separate Python model worker (Qwen3-TTS). Models come only through VOXPrint MDL into the suite's shared store.

> [!WARNING]
> **Deep alpha.** This software is experimental, and nothing is guaranteed to work. Use at your own risk.

- Build and run: [docs/rust/USAGE.md](docs/rust/USAGE.md)
- Design, CLI protocol and worker protocol: [docs/rust/DESIGN.md](docs/rust/DESIGN.md)
- Reading scripts for voice training (RU/EN, PDFs, recording tips): [docs/recording-scripts/](docs/recording-scripts/README.md)

Ready voices (no training needed): Levi and Natan (male), Miriam and Noa (female), Russian, CC0-1.0, from
[voxprint-voices-ru](https://huggingface.co/Mitroshenkov87/voxprint-voices-ru).

## Licence

The program's own code is [Apache License 2.0](LICENSE). Copyright 2026 Aleksandr Mitroshenkov.

Third-party software, models and voices have their own licences — they are not all Apache-2.0.
See [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and in the app:
Help > Licences.


## ☕ Support the Project

Donations (TRON TRC-20, USDT or TRX): `TYveZBXaSpM4FEHa6iGrc7A6zuLfS4z3x6`
Send only via the TRON (TRC-20) network; other networks lose funds permanently.
