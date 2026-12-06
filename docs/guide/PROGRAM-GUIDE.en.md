# VOXPrint AI Audiobook Builder: program guide

This guide is for everyone, no technical knowledge needed. The app turns a book into an audiobook read by a natural
voice. Everything runs on your own computer: no account, no cloud, no tracking.


## What you need

- Windows 10/11 or Linux, 64-bit.
- About 8 GB of free disk space for the narrator and the voices (5.2 GB to download once).
- An NVIDIA graphics card makes narration fast. Without one the app still works, only slower.
- An internet connection only for the first download. After that the app works offline.

## 1. Install and first start

![The welcome page](../media/welcome.jpg)

1. Run the installer and press **Next** until it finishes. The default choices suit almost everyone.
2. Start **VOXPrint AI Audiobook Builder** from the Start menu.
3. The app opens in the dark theme and in English. You can switch to the light theme or to Russian at any time in
   **Settings** (bottom left).

## 2. Download the narrator and the voices (once)

![Downloads: narrator and voices](../media/downloads.jpg)

On the first start the app opens **Downloads** and says what narration needs.

1. Press **Download needed**. This fetches the narrator (about 4.5 GB) and the 12 ready voices (about 650 MB).
2. Wait until the bar is full. You can keep using the computer; a stopped download continues where it stopped.
3. Optional: tick **Russian narration (follows stress marks)** if you will narrate Russian books. It reads Russian more
   naturally and follows stress marks.

## 3. Make an audiobook in three steps

Video: narrating a book (about a minute; the long wait is sped up).

<video controls preload="metadata" width="720" poster="../media/demo-poster.jpg">
  <source src="../media/demo.mp4" type="video/mp4">
  <source src="../media/demo.webm" type="video/webm">
  <a href="../media/demo.mp4"><img src="../media/demo-poster.jpg" width="720" alt="Video: narrating a book (about a minute; the long wait is sped up)."></a>
</video>

![Choosing a narrator voice](../media/book-voice-choice.jpg)

![The Book page, ready to narrate](../media/book.jpg)

![The Book page after narration](../media/book-narrated.jpg)

![Saving the audiobook](../media/export.jpg)

The **Book** page always shows one card at the top: **Next: ...** with the one button you need now.

1. **Choose the book.** Press **Choose the book…** and pick a text file: TXT, FB2, EPUB or Markdown. The app splits the
   book into chapters by itself.
2. **Choose who reads it.** In **Narrator voice** pick a voice and press **Listen** to hear it. Then press
   **Narrate the book**. This takes a while; you can use the computer meanwhile. If you stop, the next start continues
   where it stopped.
3. **Save the audiobook.** When all chapters are done, press **Save the audiobook…**. Choose **MP3** (plays everywhere),
   **M4B** (audiobook players; keeps chapter marks), **FLAC** (lossless) or **WAV**.
   Only MP3 and M4B need the free audio converter (ffmpeg); FLAC and WAV are written by the app itself. The Windows
   installer gets ffmpeg for you; if the app says it is missing, open **Downloads** and get **Audio converter (ffmpeg)**.

**What stays on your disk.** While it narrates, the app keeps each chapter as a lossless FLAC file in the `audio`
folder of the book folder (about half the size of the same audio as WAV). As soon as the audiobook is saved, the app
deletes those working chapter files to free disk space, and the chapters show **Saved**. To save the book again, for
example in another format, you have to narrate it again, so save it in the format you need. Books made by older
versions, with WAV chapters, still work.

## 4. The voices

![The twelve ready voices](../media/voices.jpg)

**Voices** shows every voice as a card: name, male or female, language, its natural pace and the LibriVox reader it
comes from. **Use** puts the voice into the open book, the play button plays a short sample.

| Voice | Language | Gender | Natural pace |
|---|---|---|---|
| Seremet | Russian | male | medium |
| Chulsky | Russian | male | medium |
| Tovarisch | Russian | male | brisk |
| Ponomarenko | Russian | female | medium |
| Solokha | Russian | female | medium |
| Xenium | Russian | female | brisk |
| Chenevert | English | male | medium |
| Gurzynski | English | male | brisk |
| Tucker | English | male | brisk |
| Neilson | English | female | calm |
| Carlyle | English | female | medium |
| Smallheer | English | female | brisk |

Every voice reads at the natural pace of its reader. All 12 are free for any use (CC0-1.0).

Your own voice: see the [recording and training guide](TRAINING-GUIDE.en.md).

## 5. Russian books: stress marks

Russian words with two possible stresses (за́мок / замо́к) can be fixed in the **Stress dictionary** card on the Book
page: type the word and its stressed form, for example `замОк` or `зам+ок`. Your words always win; the automatic marks
only fill in the rest. **Show marks** shows how a word or the start of the chapter will be read.

## 6. Settings

![Settings, dark theme](../media/settings.jpg)

![Settings, light theme (optional)](../media/settings-light.jpg)

- **Appearance:** theme (dark by default) and interface language.
- **Narration:** quality (**Fast** for checking a chapter, **Balanced**, **Best** takes about three times longer),
  pauses between sentences and paragraphs.
- **For experienced users:** engine, device and paths. The defaults suit almost everyone.

## 7. If something goes wrong

The app explains every problem in plain words and says what to do. The most common ones:

- **"No voice is ready yet"**: open **Downloads** and press **Download needed**.
- **"The voice engine is not installed completely"**: open **Downloads**, install what is missing, try again.
- **Narration is very slow**: the computer has no NVIDIA card the app can use. It still works; choose **Fast** quality to
  check chapters quickly.
- **Where are my files?** Books are in `Documents\VOXPrint Audiobooks`. **Show in folder** on the Book page opens the
  book's folder.

## Planned, not implemented yet

- **Voice speed modes** (for example unhurried / calm / brisk). The narration model has no rate control, so each voice
  reads at its reader's natural pace. Speed modes may come with a future model that can control the reading rate.
- **Finer voice settings.**

## Command line

Everything in this guide can also be done from a terminal. The program is `voxprint-audiobook` (Linux) or
`voxprint-audiobook.exe` (Windows, in the `bin` folder of the install folder; tick "Add the voxprint-audiobook command to the PATH of my user account" in the installer to run it
as `voxprint-audiobook` from any folder). Add `--help` to any command for its options, `--json` for machine-readable
output. Commands about one book take `--project <book folder>` (or run them inside that folder).

**Download the narrator and the voices (section 2)**

    voxprint-audiobook model list
    voxprint-audiobook model needs --feature narrate:tucker
    voxprint-audiobook model download qwen3-tts-1.7b-base voice-tucker --yes
    voxprint-audiobook model download qwen3-tts-1.7b-ru-stress ruaccent-turbo2 --yes    # optional Russian narration
    voxprint-audiobook model download ffmpeg-win --yes                                   # Windows: needed for MP3, FLAC, M4B
    voxprint-audiobook voice list --ready

Without `--yes` a download command only prints what it would fetch.

**Make an audiobook (section 3)**

    voxprint-audiobook project create ~/Audiobooks/my-book --title "My book" --language en
    voxprint-audiobook --project ~/Audiobooks/my-book text import ~/Books/my-book.epub
    voxprint-audiobook --project ~/Audiobooks/my-book chapters split --mode auto
    voxprint-audiobook --project ~/Audiobooks/my-book voice pick tucker
    voxprint-audiobook --project ~/Audiobooks/my-book narrate book
    voxprint-audiobook --project ~/Audiobooks/my-book export --format mp3 --out ~/Audiobooks/my-book.mp3

On Windows write the paths as `C:\Users\you\Documents\VOXPrint Audiobooks\my-book`. `chapters list` shows the chapters,
`narrate chapter 3` narrates one chapter, `--format` accepts `wav`, `flac`, `mp3` and `m4b` (only `mp3` and `m4b` need ffmpeg). A successful `export` deletes the working chapter files (`audio/chapter-*.flac`), and `chapters list` then shows the chapters as exported; add `--keep-audio` to keep them, for example to export a second format. Without it you must narrate again to export again. To continue a book you
started, run the same `narrate book` command again: finished parts are kept. `project show` prints the book's state.

**The voices (section 4)**

    voxprint-audiobook voice list --gender female
    voxprint-audiobook voice preview tucker --text "Hello, this is my voice." --out hello.wav
    voxprint-audiobook voice import my-voice.zip
    voxprint-audiobook voice remove tucker

`voice remove` on a ready-made voice deletes its file from the disk (download it again with `model download`).

**Russian stress marks (section 5)**

    voxprint-audiobook --project my-book stress set замок замОк
    voxprint-audiobook --project my-book stress list
    voxprint-audiobook --project my-book stress preview "В замке был замок."

**Settings (section 6)**

    voxprint-audiobook settings list
    voxprint-audiobook settings set preset fast             # fast, balanced or best
    voxprint-audiobook settings set pause_sentence_ms 750
    voxprint-audiobook storage show
    voxprint-audiobook storage set-models-dir D:\Models

**Not available in the terminal:** the dark/light theme and the interface language, **Show in folder**, playing a
sample, and the welcome screen. Those are windows features only.
