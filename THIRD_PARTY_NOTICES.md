# Third-party notices

VOXPrint AI Audiobook Builder. Copyright 2026 Aleksandr Mitroshenkov. The program itself is Apache-2.0; see LICENSE and NOTICE.

Third-party software, models and voices have their own licences. Those terms are not all Apache-2.0; please read them. This program is an independent project and is not affiliated with other products or services with similar names.

This file is generated from `credits.json` by `tools/gen_notices.py`. Edit `credits.json`, then
regenerate. The Rust crate appendix is generated with `cargo about generate --workspace about-crates.hbs`
into `licenses/rust-crates.md`.

## This program

* VOXPrint AI Audiobook Builder: Apache-2.0 — <https://github.com/Mitroshenkov87/voxprint-audiobook-builder>
* Licence text: [`LICENSE`](LICENSE), [`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt)

## User interface

### storytold/craft-libs (craft-ui, craft-theme, craft-behavior)

* Purpose: Desktop UI toolkit this window is built on.
* Licence: MIT OR Apache-2.0
* Project: <https://github.com/storytold/craft-libs>
* Status: bundled
* Note: Used at git revision a9797dd9d04e35352e98b61bd9e4d99504cffdd3.

### egui / eframe (storytold fork of emilk/egui)

* Purpose: Immediate-mode GUI that craft-ui sits on. Default fonts ship with epaint_default_fonts.
* Licence: (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0
* Project: <https://github.com/storytold/egui>
* Status: bundled
* Note: Font files are under the SIL Open Font License 1.1 and the Ubuntu Font Licence 1.0 (licenses/OFL-1.1.txt, licenses/Ubuntu-font-1.0.txt).

## Models (downloaded through MDL; not in the installer)

### Qwen3-TTS-12Hz-1.7B-Base

* Purpose: Base text-to-speech model that ready and trained voices adapt. Downloaded through VOXPrint MDL, not part of the installer.
* Licence: Apache-2.0
* Project: <https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-Base>
* Status: downloaded on first use
* Note: Copyright Alibaba Cloud / Qwen team. Used unmodified. A suite mirror may be tried first.

### Qwen3-TTS-12Hz-1.7B Russian stress model (shib79/qwen3-tts-12hz-1.7b-ru-stress-cf)

* Purpose: Optional Russian narration model that follows stress marks. Downloaded on request through VOXPrint MDL (the app offers it for Russian books); never installed by default.
* Licence: Apache-2.0
* Project: <https://huggingface.co/shib79/qwen3-tts-12hz-1.7b-ru-stress-cf>
* Status: downloaded on request
* Note: A fine-tune of Qwen3-TTS-12Hz-1.7B-Base (Apache-2.0, Alibaba Cloud / Qwen team) by the model's author; the author's card also uses the id siriusfreak/qwen3-tts-12hz-1.7b-ru-stress-cf. Used unmodified at commit 66338b83519a05e3d4f923e0f9b4cd2ce686f138; our own Hugging Face mirror is tried first. The author's card lists the training data: Russian LibriSpeech (CC-BY-4.0), phrases voiced with ESpeech-TTS-1 RL-V2 (Apache-2.0), and book texts from a dataset that declares no licence, and advises checking that before commercial use. Only the runtime files are used; the author's evaluation detector (trained with audio from a TTS under non-commercial terms) and scripts are not downloaded or shipped by this program.

### RUAccent stress data (ruaccent/accentuator, turbo2)

* Purpose: Optional data of the automatic Russian stress marker, downloaded together with the Russian model through VOXPrint MDL.
* Licence: MIT
* Project: <https://huggingface.co/ruaccent/accentuator>
* Status: downloaded on request
* Note: Copyright Den4ik (Den4ikAI). Used unmodified at commit b78ae5ea1e62beaf138bed1865cd8c3b0b5ca855; our own Hugging Face mirror is tried first.

### Huihui Gemma 4 12B abliterated Q4_K_M (GGUF)

* Purpose: Optional on-demand text model for speaker marks and book structure, run by llama.cpp.
* Licence: Apache-2.0
* Project: <https://huggingface.co/mradermacher/Huihui-gemma-4-12B-it-abliterated-GGUF>
* Status: downloaded on request
* Note: Base model: Gemma 4 12B Instruct by Google DeepMind (https://huggingface.co/google/gemma-4-12B-it, also Apache-2.0; see https://ai.google.dev/gemma/docs/gemma_4_license). Abliteration: huihui-ai/Huihui-gemma-4-12B-it-abliterated. GGUF quantization: mradermacher, revision a1aefdaefe83e63588bab0d7850d968955e58b75. Used unmodified. This is not the official Unsloth GGUF of the stock instruct model.

## Voices (CC0-1.0, from voxprint-voices-ru and voxprint-voices-en)

### Seremet

* Purpose: Ready Russian male voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-ru>
* Status: downloaded on request
* Note: Reader: Victor Seremet (LibriVox), public-domain recording https://librivox.org/childhood-2-by-leo-tolstoy/.

### Chulsky

* Purpose: Ready Russian male voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-ru>
* Status: downloaded on request
* Note: Reader: Mark Chulsky (LibriVox), public-domain recording https://librivox.org/yuletide-stories-by-nikolai-leskov/.

### Tovarisch

* Purpose: Ready Russian male voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-ru>
* Status: downloaded on request
* Note: Reader: tovarisch (LibriVox), public-domain recording https://librivox.org/zapiski-ohotnika-by-ivan-turgenev/.

### Ponomarenko

* Purpose: Ready Russian female voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-ru>
* Status: downloaded on request
* Note: Reader: Hanna Ponomarenko (LibriVox), public-domain recording https://librivox.org/russian-fairy-tales-3-by-alexander-nikolayevich-afanasyev/.

### Solokha

* Purpose: Ready Russian female voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-ru>
* Status: downloaded on request
* Note: Reader: Anastasiia Solokha (LibriVox), public-domain recording https://librivox.org/stepnyia-skazki-by-grigory-danilevsky/.

### Xenium

* Purpose: Ready Russian female voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-ru>
* Status: downloaded on request
* Note: Reader: Xenium5 (LibriVox), public-domain recording https://librivox.org/belkin-tales-by-alexander-pushkin/.

### Chenevert

* Purpose: Ready English male voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-en>
* Status: downloaded on request
* Note: Reader: Phil Chenevert (LibriVox), public-domain recording https://librivox.org/the-scarecrow-of-oz-by-l-frank-baum/.

### Gurzynski

* Purpose: Ready English male voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-en>
* Status: downloaded on request
* Note: Reader: Dan Gurzynski (LibriVox), public-domain recording https://librivox.org/the-book-of-dreams-and-ghosts-by-andrew-lang/.

### Tucker

* Purpose: Ready English male voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-en>
* Status: downloaded on request
* Note: Reader: Ben Tucker (LibriVox), public-domain recording https://librivox.org/incredible-adventures-by-algernon-blackwood/.

### Neilson

* Purpose: Ready English female voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-en>
* Status: downloaded on request
* Note: Reader: Lynda Marie Neilson (LibriVox), public-domain recording https://librivox.org/the-history-of-lady-barton-by-elizabeth-griffith/.

### Carlyle

* Purpose: Ready English female voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-en>
* Status: downloaded on request
* Note: Reader: Rosslyn Carlyle (LibriVox), public-domain recording https://librivox.org/a-little-candy-book-for-a-little-girl-by-amy-lane-waterman/.

### Smallheer

* Purpose: Ready English female voice (LoRA on Qwen3-TTS).
* Licence: CC0-1.0
* Project: <https://huggingface.co/Mitroshenkov87/voxprint-voices-en>
* Status: downloaded on request
* Note: Reader: J. M. Smallheer (LibriVox), public-domain recording https://librivox.org/lady-molly-of-scotland-yard-by-baroness-orczy/.

## Runtimes (downloaded through MDL)

### llama.cpp (build b13028, CUDA / Vulkan / CPU; Linux and Windows)

* Purpose: Runs the optional GGUF text model. The matching runtime (Linux tarball or Windows zip) is downloaded through MDL and unpacked into the app cache.
* Licence: MIT
* Project: <https://github.com/ggml-org/llama.cpp>
* Status: downloaded on request
* Note: Copyright the ggml authors. Licence text: licenses/llama.cpp.txt. Official release binaries, used unmodified. The Windows zips also carry the LLVM OpenMP runtime (Apache-2.0 WITH LLVM-exception, licence file inside the zip); the Windows CUDA runtime adds NVIDIA CUDA runtime libraries (cudart-llama-bin-win-cuda-13.5-x64.zip from the same llama.cpp release), redistributable under the NVIDIA CUDA Toolkit EULA, downloaded only on request.

### FFmpeg 8.1 (win64 LGPL build)

* Purpose: Saves audiobooks as MP3, FLAC and M4B on Windows and reads MP3/M4A recordings. Downloaded through MDL (id ffmpeg-win) and run as a separate program.
* Licence: LGPL-3.0-or-later
* Project: <https://ffmpeg.org>
* Status: downloaded on first use
* Note: Pinned unmodified build n8.1.4-4-g49be4137df from https://github.com/BtbN/FFmpeg-Builds (autobuild-2026-12-06-12-40), the lgpl variant: no GPL or non-free parts, with libmp3lame, libopus and libvorbis. Mirrored at https://huggingface.co/Mitroshenkov87/voxprint-mirror-ffmpeg. Source: https://ffmpeg.org/download.html (tag n8.1.4) and the BtbN build scripts. Licence text: licenses/ffmpeg-LGPL-3.0.txt. The program does not link to FFmpeg. FFmpeg is a trademark of Fabrice Bellard.

## Python worker

### qwen-tts (qwen-tts-hf 0.1.1.post1)

* Purpose: Qwen3-TTS model code used by the Python worker.
* Licence: Apache-2.0
* Project: <https://github.com/QwenLM/Qwen3-TTS>
* Status: bundled with the worker

### RUAccent 1.6.0 (with razdel)

* Purpose: Automatic Russian stress marking for the Russian narration model; runs in the worker on the CPU.
* Licence: MIT
* Project: <https://github.com/Den4ikAI/ruaccent>
* Status: bundled with the worker
* Note: Copyright Den4ik (Den4ikAI). Pulls in razdel (MIT, Natasha project) for sentence and word splitting. Its data comes from the MDL store, not from the package or the Hugging Face cache.

### PyTorch (torch)

* Purpose: Neural-network engine for narration and training.
* Licence: BSD-3-Clause
* Project: <https://pytorch.org>
* Status: bundled with the worker
* Note: PyTorch also bundles further third-party notices; see licenses/pytorch.txt.

### torchaudio

* Purpose: Audio helpers for PyTorch.
* Licence: BSD-2-Clause
* Project: <https://github.com/pytorch/audio>
* Status: bundled with the worker

### Transformers

* Purpose: Loads and runs the TTS model.
* Licence: Apache-2.0
* Project: <https://github.com/huggingface/transformers>
* Status: bundled with the worker

### PEFT

* Purpose: LoRA voice adapters: load, train and save.
* Licence: Apache-2.0
* Project: <https://github.com/huggingface/peft>
* Status: bundled with the worker

### Accelerate

* Purpose: Device and memory management for training and inference.
* Licence: Apache-2.0
* Project: <https://github.com/huggingface/accelerate>
* Status: bundled with the worker

### safetensors

* Purpose: Safe model weight files.
* Licence: Apache-2.0
* Project: <https://github.com/huggingface/safetensors>
* Status: bundled with the worker

### einops

* Purpose: Tensor rearranging used by the TTS stack.
* Licence: MIT
* Project: <https://github.com/arogozhnikov/einops>
* Status: bundled with the worker

### ONNX Runtime

* Purpose: ONNX inference used by the Qwen3 extra.
* Licence: MIT
* Project: <https://github.com/microsoft/onnxruntime>
* Status: bundled with the worker

### NumPy

* Purpose: Numerical arrays in the worker.
* Licence: BSD-3-Clause
* Project: <https://numpy.org>
* Status: bundled with the worker

### python-soundfile

* Purpose: Reading and writing WAV files.
* Licence: BSD-3-Clause
* Project: <https://github.com/bastibe/python-soundfile>
* Status: bundled with the worker
* Note: The wheel ships libsndfile, which is LGPL-2.1 (licenses/LGPL-2.1.txt).
* Flag: weak copyleft — shipped and disclosed; see the compliance notes below.

### libsndfile (in the soundfile wheel)

* Purpose: C library used by python-soundfile for WAV I/O. Shipped as a shared library in the wheel.
* Licence: LGPL-2.1
* Project: <https://github.com/libsndfile/libsndfile>
* Status: bundled with the worker
* Note: Weak copyleft. The program links to the bundled shared library and does not modify it. Licence text: licenses/LGPL-2.1.txt.
* Flag: weak copyleft — shipped and disclosed; see the compliance notes below.

### librosa

* Purpose: Audio resampling during voice training (librosa.resample).
* Licence: ISC
* Project: <https://librosa.org>
* Status: bundled with the worker

### soxr / libsoxr (python-soxr)

* Purpose: Resampler used by librosa.resample on the training path. The wheel includes libsoxr.
* Licence: LGPL-2.1-or-later
* Project: <https://github.com/dofuuz/python-soxr>
* Status: bundled with the worker
* Note: Weak copyleft. The program uses the wheel as shipped and does not modify it. Licence text: licenses/LGPL-2.1.txt.
* Flag: weak copyleft — shipped and disclosed; see the compliance notes below.

### huggingface_hub

* Purpose: Hub client pulled in by Transformers and related packages.
* Licence: Apache-2.0
* Project: <https://github.com/huggingface/huggingface_hub>
* Status: bundled with the worker

### tokenizers

* Purpose: Tokenizers used by Transformers.
* Licence: Apache-2.0
* Project: <https://github.com/huggingface/tokenizers>
* Status: bundled with the worker

### voxprint-common

* Purpose: Shared VOXPrint MDL client used by the worker (optional mdl extra).
* Licence: Apache-2.0
* Project: <https://github.com/Mitroshenkov87/voxprint-common>
* Status: bundled with the worker

### sox (pysox)

* Purpose: Declared in the worker's optional qwen3 extra. The Audiobook worker and qwen-tts do not import it.
* Licence: BSD-3-Clause
* Project: <https://github.com/rabitt/pysox>
* Status: declared, not imported by this app
* Note: This is a Python wrapper. The SoX C program, if present on the system, is GPL and is not shipped with this app.

### uv (Astral)

* Purpose: Python package and environment manager. The Windows installer ships uv.exe to create the worker's Python 3.14 environment; the Linux installer expects uv on PATH.
* Licence: MIT OR Apache-2.0
* Project: <https://github.com/astral-sh/uv>
* Status: bundled
* Note: Copyright Astral Software Inc. Used unmodified (release binary).

## Windows installer

### Inno Setup

* Purpose: Builds the Windows installer; its small setup runtime is part of the installer program.
* Licence: Inno Setup License (permissive; the setup programs it creates may be distributed freely)
* Project: <https://jrsoftware.org/isinfo.php>
* Status: bundled
* Note: Copyright Jordan Russell and Martijn Laan. Russian and English wizard texts come with Inno Setup.

## Rust crates called out separately

### option-ext (Rust crate)

* Purpose: Small Option helpers pulled in transitively (listed because it is MPL-2.0).
* Licence: MPL-2.0
* Project: <https://github.com/soc/option-ext>
* Status: bundled
* Note: Weak copyleft. Used unmodified as a Rust crate; source remains in the Cargo cache / crates.io. See licenses/MPL-2.0.txt and the crate appendix.
* Flag: weak copyleft — shipped and disclosed; see the compliance notes below.

### flacenc (Rust crate)

* Purpose: Lossless FLAC encoder (pure Rust): working chapter audio and FLAC export, no ffmpeg needed.
* Licence: Apache-2.0
* Project: <https://github.com/yotarok/flacenc-rs>
* Status: bundled
* Note: Used unmodified as a Rust crate.

### claxon (Rust crate)

* Purpose: FLAC decoder (pure Rust): reading the working chapter audio back for playback checks, joining and export.
* Licence: Apache-2.0
* Project: <https://github.com/ruuda/claxon>
* Status: bundled
* Note: Used unmodified as a Rust crate.

## Important compliance notes

The program's own code stays Apache-2.0. Permissive third-party licences (MIT, BSD, ISC,
CC0, Apache-2.0 and close equivalents) are used as their terms allow, with credit here.

Weak-copyleft items that are actually shipped or linked are listed above and flagged:

- **python-soundfile** — BSD-3-Clause. The wheel ships libsndfile, which is LGPL-2.1 (licenses/LGPL-2.1.txt).

- **libsndfile (in the soundfile wheel)** — LGPL-2.1. Weak copyleft. The program links to the bundled shared library and does not modify it. Licence text: licenses/LGPL-2.1.txt.

- **soxr / libsoxr (python-soxr)** — LGPL-2.1-or-later. Weak copyleft. The program uses the wheel as shipped and does not modify it. Licence text: licenses/LGPL-2.1.txt.

- **option-ext (Rust crate)** — MPL-2.0. Weak copyleft. Used unmodified as a Rust crate; source remains in the Cargo cache / crates.io. See licenses/MPL-2.0.txt and the crate appendix.

No non-commercial (CC-BY-NC or similar) component is used by this Rust app. Earlier notices
for the retired Python app listed MMS-300M (CC-BY-NC-4.0), Qt/PySide6 (LGPL), OpenVoice,
Opus-MT, DNSMOS, DeepFilterNet, Qwen3-ASR, Qwen3-ForcedAligner, SAGE FRED-T5, PyInstaller
and Inno Setup; those are no longer used and their licence texts have been dropped.

The SoX C program is GPL. It is not shipped. The optional `sox` (pysox) Python wrapper is
BSD-3-Clause and is declared in the worker extra, but this app does not import it.

Full licence texts for the licences in use are in the `licenses/` folder. The complete Rust
crate inventory (direct and transitive, excluding this project's own crates and dev-only
dependencies) follows.

## Rust crates (generated)

<!-- Generated by `cargo about generate --workspace about-crates.hbs`. Do not edit by hand. -->

### Overview

- Apache License 2.0 (381)
- MIT License (98)
- Unicode License v3 (32)
- BSD 3-Clause &quot;New&quot; or &quot;Revised&quot; License (4)
- zlib License (3)
- BSD 2-Clause &quot;Simplified&quot; License (2)
- ISC License (1)
- Mozilla Public License 2.0 (1)
- SIL Open Font License 1.1 (1)
- Ubuntu Font Licence v1.0 (1)

### Crates by licence

#### Apache License 2.0

- [xkeysym 0.2.1](https://github.com/notgull/xkeysym)

#### Apache License 2.0

- [cursor-icon 1.2.0](https://github.com/rust-windowing/cursor-icon)

#### Apache License 2.0

- [as-raw-xcb-connection 1.0.1](https://github.com/psychon/as-raw-xcb-connection)
- [claxon 0.4.3](https://github.com/ruuda/claxon)
- [flacenc 0.5.1](https://github.com/yotarok/flacenc-rs/)
- [hound 3.5.1](https://github.com/ruuda/hound)
- [kurbo 0.13.1](https://github.com/linebender/kurbo)
- [linesweeper 0.5.0](https://github.com/jneem/linesweeper)
- [nohash-hasher 0.2.0](https://github.com/paritytech/nohash-hasher)
- [polycool 0.4.0](https://github.com/linebender/kurbo)
- [raw-window-metal 1.1.0](https://github.com/rust-windowing/raw-window-metal)
- [siphasher 1.0.4](https://github.com/jedisct1/rust-siphash)
- [static_assertions 1.1.0](https://github.com/nvzqz/static-assertions-rs)
- [utf16_iter 1.1.0](https://github.com/hsivonen/utf16_iter)
- [utf8_iter 1.1.0](https://github.com/hsivonen/utf8_iter)
- [utf_types 1.0.0](https://github.com/hsivonen/utf_types)
- [write16 1.0.0](https://github.com/hsivonen/write16)
- [x11rb-protocol 0.13.2](https://github.com/psychon/x11rb)
- [x11rb 0.13.2](https://github.com/psychon/x11rb)
- [zeroize 1.9.2](https://github.com/RustCrypto/utils)
- [zeroize_derive 1.5.0](https://github.com/RustCrypto/utils)

#### Apache License 2.0

- [linux-raw-sys 0.12.1](https://github.com/sunfishcode/linux-raw-sys)
- [linux-raw-sys 0.4.15](https://github.com/sunfishcode/linux-raw-sys)
- [linux-raw-sys 0.9.4](https://github.com/sunfishcode/linux-raw-sys)
- [rustix 0.38.44](https://github.com/bytecodealliance/rustix)
- [rustix 1.1.6](https://github.com/bytecodealliance/rustix)

#### Apache License 2.0

- [peniko 0.6.1](https://github.com/linebender/peniko)

#### Apache License 2.0

- [windows-collections 0.3.2](https://github.com/microsoft/windows-rs)
- [windows-core 0.62.2](https://github.com/microsoft/windows-rs)
- [windows-future 0.3.2](https://github.com/microsoft/windows-rs)
- [windows-implement 0.60.2](https://github.com/microsoft/windows-rs)
- [windows-interface 0.59.3](https://github.com/microsoft/windows-rs)
- [windows-link 0.101.0](https://github.com/microsoft/windows-rs)
- [windows-link 0.2.1](https://github.com/microsoft/windows-rs)
- [windows-numerics 0.3.1](https://github.com/microsoft/windows-rs)
- [windows-registry 0.6.1](https://github.com/microsoft/windows-rs)
- [windows-result 0.4.1](https://github.com/microsoft/windows-rs)
- [windows-strings 0.5.1](https://github.com/microsoft/windows-rs)
- [windows-sys 0.101.0](https://github.com/microsoft/windows-rs)
- [windows-sys 0.52.0](https://github.com/microsoft/windows-rs)
- [windows-sys 0.59.0](https://github.com/microsoft/windows-rs)
- [windows-sys 0.61.2](https://github.com/microsoft/windows-rs)
- [windows-targets 0.52.6](https://github.com/microsoft/windows-rs)
- [windows-threading 0.2.1](https://github.com/microsoft/windows-rs)
- [windows 0.62.2](https://github.com/microsoft/windows-rs)
- [windows_aarch64_gnullvm 0.52.6](https://github.com/microsoft/windows-rs)
- [windows_aarch64_msvc 0.52.6](https://github.com/microsoft/windows-rs)
- [windows_i686_gnu 0.52.6](https://github.com/microsoft/windows-rs)
- [windows_i686_gnullvm 0.52.6](https://github.com/microsoft/windows-rs)
- [windows_i686_msvc 0.52.6](https://github.com/microsoft/windows-rs)
- [windows_x86_64_gnu 0.52.6](https://github.com/microsoft/windows-rs)
- [windows_x86_64_gnullvm 0.52.6](https://github.com/microsoft/windows-rs)
- [windows_x86_64_msvc 0.52.6](https://github.com/microsoft/windows-rs)

#### Apache License 2.0

- [zopfli 0.8.4](https://github.com/zopfli-rs/zopfli)

#### Apache License 2.0

- [crc-catalog 2.5.0](https://github.com/akhilles/crc-catalog.git)

#### Apache License 2.0

- [zerocopy-derive 0.8.66](https://github.com/google/zerocopy)
- [zerocopy 0.8.66](https://github.com/google/zerocopy)

#### Apache License 2.0

- [calendrical_calculations 0.2.4](https://github.com/unicode-org/icu4x)

#### Apache License 2.0

- [web-time 1.1.0](https://github.com/daxpedda/web-time)

#### Apache License 2.0

- [moxcms 0.8.1](https://github.com/awxkee/moxcms.git)
- [pxfm 0.1.30](https://github.com/awxkee/pxfm)

#### Apache License 2.0

- [xcap 0.9.8](https://github.com/nashaofu/xcap.git)

#### Apache License 2.0

- [codespan-reporting 0.13.1](https://github.com/brendanzab/codespan)
- [self_cell 1.3.0](https://github.com/Voultapher/self_cell)
- [sys-locale 0.3.2](https://github.com/1Password/sys-locale)

#### Apache License 2.0

- [craft-ui-contract 0.1.0](https://github.com/storytold/craft-libs)

#### Apache License 2.0

- [anstream 1.0.1](https://github.com/rust-cli/anstyle.git)
- [clap 4.6.10](https://github.com/clap-rs/clap)
- [clap_builder 4.6.10](https://github.com/clap-rs/clap)
- [clap_derive 4.6.9](https://github.com/clap-rs/clap)
- [clap_lex 1.1.2](https://github.com/clap-rs/clap)
- [serde_spanned 1.1.3](https://github.com/toml-rs/toml)
- [toml 1.2.3+spec-1.1.0](https://github.com/toml-rs/toml)
- [toml_datetime 1.1.3+spec-1.1.0](https://github.com/toml-rs/toml)
- [toml_edit 0.25.21+spec-1.1.0](https://github.com/toml-rs/toml)
- [toml_parser 1.1.7+spec-1.1.0](https://github.com/toml-rs/toml)
- [toml_writer 1.2.0+spec-1.1.0](https://github.com/toml-rs/toml)

#### Apache License 2.0

- [unicode-general-category 1.1.0](https://github.com/yeslogic/unicode-general-category)

#### Apache License 2.0

- [anstyle-parse 1.0.1](https://github.com/rust-cli/anstyle.git)
- [anstyle-query 1.1.6](https://github.com/rust-cli/anstyle.git)
- [anstyle-wincon 3.0.12](https://github.com/rust-cli/anstyle.git)
- [anstyle 1.0.15](https://github.com/rust-cli/anstyle.git)
- [cobs 0.3.0](https://github.com/jamesmunns/cobs.rs)
- [colorchoice 1.0.6](https://github.com/rust-cli/anstyle.git)
- [crc32fast 1.5.6](https://github.com/srijs/rust-crc32fast)
- [foreign-types-macros 0.2.4](https://github.com/sfackler/foreign-types)
- [foreign-types-shared 0.3.1](https://github.com/sfackler/foreign-types)
- [foreign-types 0.5.0](https://github.com/sfackler/foreign-types)
- [hex 0.4.3](https://github.com/KokaKiwi/rust-hex)
- [is_terminal_polyfill 1.70.2](https://github.com/polyfill-rs/is_terminal_polyfill)
- [jni-sys 0.3.1](https://github.com/jni-rs/jni-sys)
- [jni-sys 0.4.1](https://github.com/jni-rs/jni-sys)
- [once_cell_polyfill 1.70.2](https://github.com/polyfill-rs/once_cell_polyfill)

#### Apache License 2.0

- [async-broadcast 0.7.2](https://github.com/smol-rs/async-broadcast)

#### Apache License 2.0

- [crc 3.4.0](https://github.com/mrhooray/crc-rs.git)

#### Apache License 2.0

- [futures-core 0.3.34](https://github.com/rust-lang/futures-rs)
- [futures-io 0.3.34](https://github.com/rust-lang/futures-rs)
- [futures-task 0.3.34](https://github.com/rust-lang/futures-rs)
- [futures-util 0.3.34](https://github.com/rust-lang/futures-rs)

#### Apache License 2.0

- [typenum 1.20.1](https://github.com/paholg/typenum)

#### Apache License 2.0

- [ctrlc 3.5.4](https://github.com/Detegr/rust-ctrlc.git)

#### Apache License 2.0

- [iana-time-zone-haiku 0.1.2](https://github.com/strawlab/iana-time-zone)
- [iana-time-zone 0.1.65](https://github.com/strawlab/iana-time-zone)

#### Apache License 2.0

- [gpu-allocator 0.28.0](https://github.com/Traverse-Research/gpu-allocator)

#### Apache License 2.0

- [memmap2 0.9.12](https://github.com/RazrFalcon/memmap2-rs)

#### Apache License 2.0

- [keyboard-types 0.8.3](https://github.com/rust-windowing/keyboard-types)

#### Apache License 2.0

- [ahash 0.8.16](https://github.com/tkaitchuck/ahash)
- [arrayvec 0.7.9](https://github.com/bluss/arrayvec)
- [async-channel 2.5.0](https://github.com/smol-rs/async-channel)
- [async-executor 1.14.1](https://github.com/smol-rs/async-executor)
- [async-io 2.6.0](https://github.com/smol-rs/async-io)
- [async-lock 3.5.0](https://github.com/smol-rs/async-lock)
- [async-process 2.5.0](https://github.com/smol-rs/async-process)
- [async-signal 0.2.14](https://github.com/smol-rs/async-signal)
- [async-task 4.8.0](https://github.com/smol-rs/async-task)
- [atomic-waker 1.1.2](https://github.com/smol-rs/atomic-waker)
- [bitflags 1.3.2](https://github.com/bitflags/bitflags)
- [bitflags 2.13.2](https://github.com/bitflags/bitflags)
- [blocking 1.7.0](https://github.com/smol-rs/blocking)
- [bumpalo 3.20.4](https://github.com/fitzgen/bumpalo)
- [cfg-if 1.0.5](https://github.com/rust-lang/cfg-if)
- [concurrent-queue 2.5.0](https://github.com/smol-rs/concurrent-queue)
- [core-foundation-sys 0.8.7](https://github.com/servo/core-foundation-rs)
- [core-foundation 0.9.4](https://github.com/servo/core-foundation-rs)
- [core-graphics-types 0.1.3](https://github.com/servo/core-foundation-rs)
- [core-graphics 0.23.2](https://github.com/servo/core-foundation-rs)
- [crossbeam-channel 0.5.17](https://github.com/crossbeam-rs/crossbeam)
- [crossbeam-utils 0.8.23](https://github.com/crossbeam-rs/crossbeam)
- [data-url 0.3.2](https://github.com/servo/rust-url)
- [displaydoc 0.2.7](https://github.com/yaahc/displaydoc)
- [either 1.19.0](https://github.com/rayon-rs/either)
- [equivalent 1.0.3](https://github.com/indexmap-rs/equivalent)
- [errno 0.3.15](https://github.com/lambda-fairy/rust-errno)
- [euclid 0.22.14](https://github.com/servo/euclid)
- [event-listener-strategy 0.5.4](https://github.com/smol-rs/event-listener-strategy)
- [event-listener 5.4.2](https://github.com/smol-rs/event-listener)
- [fastrand 2.5.0](https://github.com/smol-rs/fastrand)
- [flate2 1.1.11](https://github.com/rust-lang/flate2-rs)
- [form_urlencoded 1.2.3](https://github.com/servo/rust-url)
- [fs4 0.13.1](https://github.com/al8n/fs4-rs)
- [futures-lite 2.7.0](https://github.com/smol-rs/futures-lite)
- [gethostname 1.1.0](https://codeberg.org/swsnr/gethostname.rs.git)
- [hash32 0.3.1](https://github.com/japaric/hash32)
- [hashbrown 0.16.1](https://github.com/rust-lang/hashbrown)
- [hashbrown 0.17.2](https://github.com/rust-lang/hashbrown)
- [heapless 0.8.0](https://github.com/rust-embedded/heapless)
- [heck 0.5.0](https://github.com/withoutboats/heck)
- [hermit-abi 0.5.3](https://github.com/hermit-os/hermit-rs)
- [idna 1.1.0](https://github.com/servo/rust-url/)
- [idna_adapter 1.2.2](https://github.com/hsivonen/idna_adapter)
- [indexmap 2.14.2](https://github.com/indexmap-rs/indexmap)
- [itertools 0.15.0](https://github.com/rust-itertools/itertools)
- [js-sys 0.3.107](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys)
- [khronos-egl 6.0.0](https://github.com/timothee-haudebourg/khronos-egl)
- [linux-raw-sys 0.12.1](https://github.com/sunfishcode/linux-raw-sys)
- [linux-raw-sys 0.4.15](https://github.com/sunfishcode/linux-raw-sys)
- [linux-raw-sys 0.9.4](https://github.com/sunfishcode/linux-raw-sys)
- [lock_api 0.4.14](https://github.com/Amanieu/parking_lot)
- [log 0.4.35](https://github.com/rust-lang/log)
- [muda 0.21.2](https://github.com/tauri-apps/muda)
- [num-traits 0.2.19](https://github.com/rust-num/num-traits)
- [once_cell 1.21.4](https://github.com/matklad/once_cell)
- [ordered-stream 0.2.0](https://github.com/danieldg/ordered-stream)
- [parking 2.2.1](https://github.com/smol-rs/parking)
- [parking_lot 0.12.5](https://github.com/Amanieu/parking_lot)
- [parking_lot_core 0.9.12](https://github.com/Amanieu/parking_lot)
- [percent-encoding 2.3.2](https://github.com/servo/rust-url/)
- [piper 0.2.5](https://github.com/smol-rs/piper)
- [plain 0.2.3](https://github.com/randomites/plain)
- [png 0.18.1](https://github.com/image-rs/image-png)
- [polling 3.12.0](https://github.com/smol-rs/polling)
- [pollster 0.4.0](https://github.com/zesterer/pollster)
- [pollster 1.0.3](https://github.com/zesterer/pollster)
- [postcard 1.2.0](https://github.com/jamesmunns/postcard)
- [regex-automata 0.4.19](https://github.com/rust-lang/regex)
- [regex-syntax 0.8.12](https://github.com/rust-lang/regex)
- [regex 1.13.2](https://github.com/rust-lang/regex)
- [renderdoc-sys 1.1.0](https://github.com/ebkalderon/renderdoc-rs)
- [roxmltree 0.21.2](https://github.com/RazrFalcon/roxmltree)
- [rustc-hash 1.1.0](https://github.com/rust-lang-nursery/rustc-hash)
- [rustix 0.38.44](https://github.com/bytecodealliance/rustix)
- [rustix 1.1.6](https://github.com/bytecodealliance/rustix)
- [scoped-tls 1.0.1](https://github.com/alexcrichton/scoped-tls)
- [scopeguard 1.2.0](https://github.com/bluss/scopeguard)
- [send_wrapper 0.6.0](https://github.com/thk1/send_wrapper)
- [signal-hook-registry 1.4.8](https://github.com/vorner/signal-hook)
- [simd_cesu8 1.2.0](https://github.com/seancroach/simd_cesu8)
- [simplecss 0.2.2](https://github.com/linebender/simplecss)
- [smallvec 1.16.6](https://github.com/smallvec/smallvec)
- [smol_str 0.2.2](https://github.com/rust-analyzer/smol_str)
- [stable_deref_trait 1.2.1](https://github.com/storyyeller/stable_deref_trait)
- [svgtypes 0.16.2](https://github.com/linebender/svgtypes)
- [tempfile 3.27.0](https://github.com/Stebalien/tempfile)
- [unicode-bidi 0.3.18](https://github.com/servo/unicode-bidi)
- [unicode-properties 0.1.5](https://github.com/unicode-rs/unicode-properties)
- [unicode-segmentation 1.13.3](https://github.com/unicode-rs/unicode-segmentation)
- [unicode-width 0.2.3](https://github.com/unicode-rs/unicode-width)
- [url 2.5.9](https://github.com/servo/rust-url)
- [uuid 1.29.3](https://github.com/uuid-rs/uuid)
- [wasm-bindgen-futures 0.4.80](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures)
- [wasm-bindgen-macro-support 0.2.130](https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support)
- [wasm-bindgen-macro 0.2.130](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro)
- [wasm-bindgen-shared 0.2.130](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared)
- [wasm-bindgen 0.2.130](https://github.com/wasm-bindgen/wasm-bindgen)
- [web-sys 0.3.107](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys)

#### Apache License 2.0

- [bit-set 0.10.0](https://github.com/contain-rs/bit-set)
- [bit-vec 0.9.1](https://github.com/contain-rs/bit-vec)
- [downcast-rs 1.2.1](https://github.com/marcianx/downcast-rs)
- [presser 0.3.1](https://github.com/EmbarkStudios/presser)

#### Apache License 2.0

- [block-buffer 0.10.4](https://github.com/RustCrypto/utils)
- [chacha20 0.10.2](https://github.com/RustCrypto/stream-ciphers)
- [cpufeatures 0.2.17](https://github.com/RustCrypto/utils)
- [cpufeatures 0.3.1](https://github.com/RustCrypto/utils)
- [crypto-common 0.1.7](https://github.com/RustCrypto/traits)
- [digest 0.10.7](https://github.com/RustCrypto/traits)
- [md-5 0.10.6](https://github.com/RustCrypto/hashes)
- [sha2 0.10.9](https://github.com/RustCrypto/hashes)

#### Apache License 2.0

- [rand_core 0.10.1](https://github.com/rust-random/rand_core)

#### Apache License 2.0

- [getrandom 0.4.3](https://github.com/rust-random/getrandom)

#### Apache License 2.0

- [adler2 2.0.1](https://github.com/oyvindln/adler2)
- [proc-macro-crate 3.5.0](https://github.com/bkchr/proc-macro-crate)

#### Apache License 2.0

- [async-recursion 1.2.0](https://github.com/dcchut/async-recursion)
- [glow 0.17.0](https://github.com/grovesNL/glow)

#### Apache License 2.0

- [font-types 0.12.7](https://github.com/googlefonts/fontations)
- [read-fonts 0.41.0](https://github.com/googlefonts/fontations)
- [read-fonts 0.43.3](https://github.com/googlefonts/fontations)
- [read-fonts 0.44.0](https://github.com/googlefonts/fontations)
- [skrifa 0.44.0](https://github.com/googlefonts/fontations)
- [skrifa 0.47.0](https://github.com/googlefonts/fontations)

#### Apache License 2.0

- [enumflags2 0.7.12](https://github.com/meithecatte/enumflags2)

#### Apache License 2.0

- [enumflags2_derive 0.7.12](https://github.com/meithecatte/enumflags2)

#### Apache License 2.0

- [ash 0.38.0+1.3.281](https://github.com/ash-rs/ash)

#### Apache License 2.0

- [glutin_wgl_sys 0.6.1](https://github.com/rust-windowing/glutin)

#### Apache License 2.0

- [winit 0.30.13](https://github.com/rust-windowing/winit)
- [winit 0.30.13](https://github.com/rust-windowing/winit)
- [dpi 0.1.2](https://github.com/rust-windowing/winit)

#### Apache License 2.0

- [bytemuck 1.25.2](https://github.com/Lokathor/bytemuck)
- [bytemuck_derive 1.12.1](https://github.com/Lokathor/bytemuck)

#### Apache License 2.0

- [craft-appkit 0.1.0](https://github.com/storytold/craft-libs)
- [craft-atomic 0.1.0](https://github.com/storytold/craft-libs)
- [craft-behavior 0.1.0](https://github.com/storytold/craft-libs)
- [craft-cloud-ui 0.1.0](https://github.com/storytold/craft-libs)
- [craft-codepage 0.1.0](https://github.com/storytold/craft-libs)
- [craft-dialogs 0.1.0](https://github.com/storytold/craft-libs)
- [craft-docpath 0.1.0](https://github.com/storytold/craft-libs)
- [craft-font-catalog 0.1.0](https://github.com/storytold/craft-libs)
- [craft-fonts-build 0.1.0](https://github.com/storytold/craft-libs)
- [craft-host 0.1.0](https://github.com/storytold/craft-libs)
- [craft-i18n 0.1.0](https://github.com/storytold/craft-libs)
- [craft-keymap 0.1.0](https://github.com/storytold/craft-libs)
- [craft-pdf 0.1.0](https://github.com/storytold/craft-libs)
- [craft-platform 0.1.0](https://github.com/storytold/craft-libs)
- [craft-quit 0.1.0](https://github.com/storytold/craft-libs)
- [craft-settings 0.1.0](https://github.com/storytold/craft-libs)
- [craft-svg 0.1.0](https://github.com/storytold/craft-libs)
- [craft-theme 0.1.0](https://github.com/storytold/craft-libs)
- [craft-tracked 0.1.0](https://github.com/storytold/craft-libs)
- [craft-ui-canvas 0.1.0](https://github.com/storytold/craft-libs)
- [craft-ui-macros 0.1.0](https://github.com/storytold/craft-libs)
- [craft-ui-panels 0.1.0](https://github.com/storytold/craft-libs)
- [craft-ui-patterns 0.1.0](https://github.com/storytold/craft-libs)
- [craft-ui-shell 0.1.0](https://github.com/storytold/craft-libs)
- [craft-ui-widgets 0.1.0](https://github.com/storytold/craft-libs)
- [craft-ui 0.1.0](https://github.com/storytold/craft-libs)
- [craft-win32 0.1.0](https://github.com/storytold/craft-libs)
- [craft-window 0.1.0](https://github.com/storytold/craft-libs)
- [craft-xml 0.1.0](https://github.com/storytold/craft-libs)
- [ecolor 0.37.0](https://github.com/emilk/egui)
- [eframe 0.37.0](https://github.com/emilk/egui/tree/main/crates/eframe)
- [egui-wgpu 0.37.0](https://github.com/emilk/egui/tree/main/crates/egui-wgpu)
- [egui-winit 0.37.0](https://github.com/emilk/egui/tree/main/crates/egui-winit)
- [egui 0.37.0](https://github.com/emilk/egui)
- [emath 0.37.0](https://github.com/emilk/egui/tree/main/crates/emath)
- [epaint 0.37.0](https://github.com/emilk/egui/tree/main/crates/epaint)
- [epaint_default_fonts 0.37.0](https://github.com/emilk/egui/tree/main/crates/epaint_default_fonts)
- [vectorcraft-geom 0.18.0](https://crates.io/crates/vectorcraft-geom)
- [vectorcraft-pathops 0.18.0](https://crates.io/crates/vectorcraft-pathops)
- [vxa-cli 0.1.0](https://crates.io/crates/vxa-cli)
- [vxa-core 0.1.0](https://crates.io/crates/vxa-core)
- [vxa-ui 0.1.0](https://crates.io/crates/vxa-ui)
- [accesskit 0.25.2](https://github.com/AccessKit/accesskit)
- [allocator-api2 0.2.22](https://github.com/zakarumych/allocator-api2)
- [android-activity 0.6.1](https://github.com/rust-mobile/android-activity)
- [android_system_properties 0.1.7](https://github.com/nical/android_system_properties)
- [async-trait 0.1.92](https://github.com/dtolnay/async-trait)
- [color 0.3.3](https://github.com/linebender/color)
- [constant_time_eq 0.6.2](https://codeberg.org/cesarb/constant_time_eq)
- [dirs-sys 0.5.0](https://github.com/dirs-dev/dirs-sys-rs)
- [dirs 6.0.0](https://github.com/soc/dirs-rs)
- [dirs 7.0.0](https://codeberg.org/dirs/dirs-rs)
- [dispatch2 0.3.1](https://github.com/madsmtm/objc2)
- [document-features 0.2.12](https://github.com/slint-ui/document-features)
- [fdeflate 0.3.7](https://github.com/image-rs/fdeflate)
- [fearless_simd 0.4.1](https://github.com/linebender/fearless_simd)
- [gl 0.14.0](https://github.com/brendanzab/gl-rs/)
- [guillotiere 0.7.0](https://github.com/nical/guillotiere)
- [half 2.7.1](https://github.com/VoidStarKat/half-rs)
- [image 0.25.10](https://github.com/image-rs/image)
- [inventory 0.3.25](https://github.com/dtolnay/inventory)
- [itoa 1.0.19](https://github.com/dtolnay/itoa)
- [jni-macros 0.22.4](https://github.com/jni-rs/jni-rs)
- [jni-sys-macros 0.4.1](https://github.com/jni-rs/jni-sys)
- [jni 0.22.4](https://github.com/jni-rs/jni-rs)
- [libc 0.2.191](https://github.com/rust-lang/libc)
- [linebender_resource_handle 0.1.1](https://github.com/linebender/raw_resource_handle)
- [litrs 1.1.0](https://github.com/LukasKalbertodt/litrs)
- [miniz_oxide 0.8.9](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide)
- [miniz_oxide 0.9.1](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide)
- [naga-types 30.0.2](https://github.com/gfx-rs/wgpu)
- [naga 30.0.2](https://github.com/gfx-rs/wgpu)
- [ndk-context 0.1.1](https://github.com/rust-windowing/android-ndk-rs)
- [ndk-sys 0.6.0+11769913](https://github.com/rust-mobile/ndk)
- [ndk 0.9.0](https://github.com/rust-mobile/ndk)
- [num_enum 0.7.6](https://github.com/illicitonion/num_enum)
- [num_enum_derive 0.7.6](https://github.com/illicitonion/num_enum)
- [objc2-app-kit 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-av-foundation 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-avf-audio 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-cloud-kit 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-audio-types 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-audio 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-data 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-foundation 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-graphics 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-image 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-media 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-text 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-core-video 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-image-io 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-media-toolbox 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-metal 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-quartz-core 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-ui-kit 0.3.2](https://github.com/madsmtm/objc2)
- [pin-project-internal 1.2.0](https://github.com/taiki-e/pin-project)
- [pin-project-lite 0.2.19](https://github.com/taiki-e/pin-project-lite)
- [pin-project 1.2.0](https://github.com/taiki-e/pin-project)
- [portable-atomic-util 0.2.8](https://github.com/taiki-e/portable-atomic-util)
- [portable-atomic 1.15.0](https://github.com/taiki-e/portable-atomic)
- [proc-macro2 1.0.107](https://github.com/dtolnay/proc-macro2)
- [profiling 1.0.18](https://github.com/aclysma/profiling)
- [quote 1.0.47](https://github.com/dtolnay/quote)
- [r-efi 6.0.0](https://github.com/r-efi/r-efi)
- [rand 0.10.4](https://github.com/rust-random/rand)
- [range-alloc 0.1.5](https://github.com/gfx-rs/range-alloc)
- [raw-window-handle 0.6.2](https://github.com/rust-windowing/raw-window-handle)
- [resvg 0.48.1](https://github.com/linebender/resvg)
- [rustc-hash 2.1.4](https://github.com/rust-lang/rustc-hash)
- [rustversion 1.0.23](https://github.com/dtolnay/rustversion)
- [seq-macro 0.3.6](https://github.com/dtolnay/seq-macro)
- [serde 1.0.229](https://github.com/serde-rs/serde)
- [serde_core 1.0.229](https://github.com/serde-rs/serde)
- [serde_derive 1.0.229](https://github.com/serde-rs/serde)
- [serde_json 1.0.154](https://github.com/serde-rs/json)
- [serde_repr 0.1.21](https://github.com/dtolnay/serde-repr)
- [simdutf8 0.1.5](https://github.com/rusticstuff/simdutf8)
- [spirv 0.4.0+sdk-1.4.341.0](https://github.com/gfx-rs/rspirv)
- [syn 2.0.119](https://github.com/dtolnay/syn)
- [syn 3.0.10](https://github.com/dtolnay/syn)
- [thiserror-impl 1.0.69](https://github.com/dtolnay/thiserror)
- [thiserror-impl 2.0.21](https://github.com/dtolnay/thiserror)
- [thiserror 1.0.69](https://github.com/dtolnay/thiserror)
- [thiserror 2.0.21](https://github.com/dtolnay/thiserror)
- [type-map 0.5.1](https://github.com/kardeiz/type-map)
- [typed-path 0.13.0](https://github.com/chipsenkbeil/typed-path)
- [typeid 1.0.3](https://github.com/dtolnay/typeid)
- [unicode-ident 1.0.27](https://github.com/dtolnay/unicode-ident)
- [usvg 0.48.1](https://github.com/linebender/resvg)
- [utf8parse 0.2.2](https://github.com/alacritty/vte)
- [vello_common 0.2.0](https://github.com/linebender/vello)
- [vello_cpu 0.2.0](https://github.com/linebender/vello)
- [wgpu-core-deps-apple 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu-core-deps-emscripten 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu-core-deps-wasm 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu-core-deps-windows-linux-android 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu-core 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu-hal 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu-naga-bridge 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu-types 30.0.2](https://github.com/gfx-rs/wgpu)
- [wgpu 30.0.2](https://github.com/gfx-rs/wgpu)
- [widestring 1.2.1](https://github.com/VoidStarKat/widestring-rs)

#### Apache License 2.0

- [chrono 0.4.45](https://github.com/chronotope/chrono)

#### BSD 2-Clause &quot;Simplified&quot; License

- [arrayref 0.3.9](https://github.com/droundy/arrayref)

#### BSD 2-Clause &quot;Simplified&quot; License

- [libwayshot-xcap 0.3.3](https://github.com/nashaofu/wayshot)

#### BSD 3-Clause &quot;New&quot; or &quot;Revised&quot; License

- [tiny-skia-path 0.12.0](https://github.com/linebender/tiny-skia/tree/master/path)
- [tiny-skia 0.12.0](https://github.com/linebender/tiny-skia)

#### BSD 3-Clause &quot;New&quot; or &quot;Revised&quot; License

- [alloc-no-stdlib 3.0.0](https://github.com/dropbox/rust-alloc-no-stdlib)

#### BSD 3-Clause &quot;New&quot; or &quot;Revised&quot; License

- [alloc-stdlib 0.3.0](https://github.com/dropbox/rust-alloc-no-stdlib)

#### ISC License

- [libloading 0.8.9](https://github.com/nagisa/rust_libloading/)

#### MIT License

- [uds_windows 1.2.1](https://github.com/haraldh/rust_uds_windows)

#### MIT License

- [xcb 1.7.1](https://github.com/rust-x-bindings/rust-xcb)

#### MIT License

- [xcb 1.7.1](https://github.com/rust-x-bindings/rust-xcb)

#### MIT License

- [nom 8.0.0](https://github.com/rust-bakery/nom)

#### MIT License

- [float-cmp 0.9.0](https://github.com/mikedilger/float-cmp)

#### MIT License

- [wayland-backend 0.3.17](https://github.com/smithay/wayland-rs)
- [wayland-client 0.31.15](https://github.com/smithay/wayland-rs)
- [wayland-cursor 0.31.14](https://github.com/smithay/wayland-rs)
- [wayland-protocols-wlr 0.3.12](https://github.com/smithay/wayland-rs)
- [wayland-protocols 0.32.13](https://github.com/smithay/wayland-rs)
- [wayland-scanner 0.31.11](https://github.com/smithay/wayland-rs)
- [wayland-server 0.31.14](https://github.com/smithay/wayland-rs)
- [wayland-sys 0.31.11](https://github.com/smithay/wayland-rs)

#### MIT License

- [ordered-float 5.5.1](https://github.com/reem/rust-ordered-float)

#### MIT License

- [dlib 0.5.3](https://github.com/elinorbgr/dlib)

#### MIT License

- [memoffset 0.9.1](https://github.com/Gilnaa/memoffset)

#### MIT License

- [redox_syscall 0.4.1](https://gitlab.redox-os.org/redox-os/syscall)
- [redox_syscall 0.5.18](https://gitlab.redox-os.org/redox-os/syscall)
- [redox_syscall 0.9.5](https://gitlab.redox-os.org/redox-os/kernel)

#### MIT License

- [bytes 1.12.2](https://github.com/tokio-rs/bytes)

#### MIT License

- [smithay-client-toolkit 0.19.2](https://github.com/smithay/client-toolkit)

#### MIT License

- [calloop 0.13.0](https://github.com/Smithay/calloop)

#### MIT License

- [slab 0.4.12](https://github.com/tokio-rs/slab)

#### MIT License

- [tracing-attributes 0.1.31](https://github.com/tokio-rs/tracing)
- [tracing-core 0.1.36](https://github.com/tokio-rs/tracing)
- [tracing 0.1.44](https://github.com/tokio-rs/tracing)

#### MIT License

- [pico-args 0.5.0](https://github.com/RazrFalcon/pico-args)

#### MIT License

- [winsafe 0.0.29](https://github.com/rodrigocfd/winsafe)

#### MIT License

- [strict-num 0.1.1](https://github.com/RazrFalcon/strict-num)

#### MIT License

- [calloop-wayland-source 0.3.0](https://github.com/smithay/calloop-wayland-source)

#### MIT License

- [wayland-csd-frame 0.3.0](https://github.com/rust-windowing/wayland-csd-frame)

#### MIT License

- [zbus 5.19.0](https://github.com/z-galaxy/zbus/)
- [zbus_macros 5.19.0](https://github.com/z-galaxy/zbus/)
- [zbus_names 4.3.5](https://github.com/z-galaxy/zbus/)
- [zvariant 5.15.1](https://github.com/z-galaxy/zbus/)
- [zvariant_derive 5.15.1](https://github.com/z-galaxy/zbus/)

#### MIT License

- [zcheapstr 1.4.0](https://github.com/z-galaxy/zcheapstr/)

#### MIT License

- [synstructure 0.14.0](https://github.com/mystor/synstructure)

#### MIT License

- [libspa-sys 0.10.1](https://gitlab.freedesktop.org/pipewire/pipewire-rs)
- [libspa 0.10.1](https://gitlab.freedesktop.org/pipewire/pipewire-rs)
- [pipewire-sys 0.10.1](https://gitlab.freedesktop.org/pipewire/pipewire-rs)
- [pipewire 0.10.1](https://gitlab.freedesktop.org/pipewire/pipewire-rs)

#### MIT License

- [wayland-protocols 0.32.13](https://github.com/smithay/wayland-rs)

#### MIT License

- [imagesize 0.15.0](https://github.com/Roughsketch/imagesize)

#### MIT License

- [gbm 0.18.0](https://github.com/Smithay/gbm.rs)

#### MIT License

- [rgb 0.8.53](https://github.com/kornelski/rust-rgb)

#### MIT License

- [rfd 0.17.2](https://github.com/PolyMeilex/rfd)

#### MIT License

- [android-properties 0.2.2](https://github.com/miklelappo/android-properties)

#### MIT License

- [xcursor 0.3.12](https://github.com/esposm03/xcursor-rs)

#### MIT License

- [rfd 0.17.2](https://github.com/PolyMeilex/rfd)

#### MIT License

- [libredox 0.1.25](https://gitlab.redox-os.org/redox-os/libredox.git)

#### MIT License

- [core_maths 0.1.1](https://github.com/robertbastian/core_maths)

#### MIT License

- [block2 0.5.1](https://github.com/madsmtm/objc2)
- [block2 0.6.2](https://github.com/madsmtm/objc2)
- [brotli-decompressor 6.4.2](https://github.com/dropbox/rust-brotli-decompressor)
- [cookie-factory 0.3.3](https://github.com/rust-bakery/cookie-factory)
- [dispatch 0.2.0](http://github.com/SSheldon/rust-dispatch)
- [dpi 0.1.2](https://github.com/rust-windowing/winit)
- [drm-fourcc 2.2.0](https://github.com/danielzfranklin/drm-fourcc-rs)
- [gbm-sys 0.4.0](https://github.com/Drakulix/gbm.rs/tree/master/gbm-sys)
- [libm 0.2.16](https://github.com/rust-lang/compiler-builtins)
- [objc-sys 0.3.5](https://github.com/madsmtm/objc2)
- [objc2-app-kit 0.2.2](https://github.com/madsmtm/objc2)
- [objc2-encode 4.1.0](https://github.com/madsmtm/objc2)
- [objc2-foundation 0.2.2](https://github.com/madsmtm/objc2)
- [objc2-foundation 0.3.2](https://github.com/madsmtm/objc2)
- [objc2-ui-kit 0.2.2](https://github.com/madsmtm/objc2)
- [objc2 0.5.3](https://github.com/madsmtm/objc2)
- [objc2 0.6.5](https://github.com/madsmtm/objc2)

#### MIT License

- [tokio 1.54.1](https://github.com/tokio-rs/tokio)

#### MIT License

- [simd-adler32 0.3.10](https://github.com/mcountryman/simd-adler32)

#### MIT License

- [drm-ffi 0.9.1](https://github.com/Smithay/drm-rs)
- [drm-sys 0.8.1](https://github.com/Smithay/drm-rs)
- [drm 0.14.1](https://github.com/Smithay/drm-rs)
- [drm 0.15.0](https://github.com/Smithay/drm-rs)
- [endi 1.1.1](https://github.com/zeenix/endi)
- [x11-dl 2.21.0](https://github.com/AltF02/x11-rs.git)
- [zmij 1.0.23](https://github.com/dtolnay/zmij)
- [zvariant_utils 4.2.0](https://github.com/z-galaxy/zbus/)

#### MIT License

- [winnow 1.0.5](https://github.com/winnow-rs/winnow)

#### MIT License

- [tracing-core 0.1.36](https://github.com/tokio-rs/tracing)
- [zip 9.9.0](https://github.com/zip-rs/zip2)

#### MIT License

- [aho-corasick 1.1.5](https://github.com/BurntSushi/aho-corasick)
- [byteorder-lite 0.1.0](https://github.com/image-rs/byteorder-lite)
- [byteorder 1.5.1](https://github.com/BurntSushi/byteorder)
- [memchr 2.8.3](https://github.com/BurntSushi/memchr)

#### MIT License

- [nix 0.32.0](https://github.com/nix-rust/nix)

#### MIT License

- [strsim 0.11.1](https://github.com/rapidfuzz/strsim-rs)

#### MIT License

- [combine 4.6.9](https://github.com/Marwes/combine)

#### MIT License

- [orbclient 0.3.55](https://gitlab.redox-os.org/redox-os/orbclient)

#### MIT License

- [quick-xml 0.42.0](https://github.com/tafia/quick-xml)

#### MIT License

- [redox_users 0.5.3](https://gitlab.redox-os.org/redox-os/users)

#### MIT License

- [xkbcommon-dl 0.4.2](https://github.com/rust-windowing/xkbcommon-dl)

#### MIT License

- [harfrust 0.12.0](https://github.com/harfbuzz/harfrust)
- [harfrust 0.13.3](https://github.com/harfbuzz/harfrust)

#### MIT License

- [crunchy 0.2.4](https://github.com/eira-fransham/crunchy)

#### MIT License

- [generic-array 0.14.7](https://github.com/fizyk20/generic-array.git)

#### MIT License

- [quick-xml 0.41.0](https://github.com/tafia/quick-xml)

#### Mozilla Public License 2.0

- [option-ext 0.2.0](https://github.com/soc/option-ext.git)

#### SIL Open Font License 1.1

- [epaint_default_fonts 0.37.0](https://github.com/emilk/egui/tree/main/crates/epaint_default_fonts)

#### Ubuntu Font Licence v1.0

- [epaint_default_fonts 0.37.0](https://github.com/emilk/egui/tree/main/crates/epaint_default_fonts)

#### Unicode License v3

- [unicode-ident 1.0.27](https://github.com/dtolnay/unicode-ident)

#### Unicode License v3

- [unicode-properties 0.1.5](https://github.com/unicode-rs/unicode-properties)

#### Unicode License v3

- [fixed_decimal 0.7.3](https://github.com/unicode-org/icu4x)
- [icu_calendar 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_collator 2.3.1](https://github.com/unicode-org/icu4x)
- [icu_collections 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_datetime 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_decimal 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_locale_core 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_locale_fallback 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_locale_fallback_data 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_normalizer 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_normalizer_data 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_pattern 0.5.1](https://github.com/unicode-org/icu4x)
- [icu_plurals 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_properties 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_properties_data 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_provider 2.3.1](https://github.com/unicode-org/icu4x)
- [icu_provider_adapters 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_provider_blob 2.3.0](https://github.com/unicode-org/icu4x)
- [icu_time 2.3.0](https://github.com/unicode-org/icu4x)
- [litemap 0.8.3](https://github.com/unicode-org/icu4x)
- [potential_utf 0.1.6](https://github.com/unicode-org/icu4x)
- [tinystr 0.8.5](https://github.com/unicode-org/icu4x)
- [writeable 0.6.4](https://github.com/unicode-org/icu4x)
- [yoke-derive 0.8.4](https://github.com/unicode-org/icu4x)
- [yoke 0.8.4](https://github.com/unicode-org/icu4x)
- [zerofrom-derive 0.1.8](https://github.com/unicode-org/icu4x)
- [zerofrom 0.1.8](https://github.com/unicode-org/icu4x)
- [zerotrie 0.2.5](https://github.com/unicode-org/icu4x)
- [zerovec-derive 0.11.7](https://github.com/unicode-org/icu4x)
- [zerovec 0.11.9](https://github.com/unicode-org/icu4x)

#### zlib License

- [zlib-rs 0.6.9](https://github.com/trifectatechfoundation/zlib-rs)

#### zlib License

- [slotmap 1.1.1](https://github.com/orlp/slotmap)

#### zlib License

- [foldhash 0.2.0](https://github.com/orlp/foldhash)


