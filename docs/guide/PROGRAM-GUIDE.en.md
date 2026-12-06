# VOXPrint AI Audiobook Builder: program guide

This guide is for everyone, no technical knowledge needed. The app turns a book into an audiobook read by a natural
voice. Everything runs on your own computer: no account, no cloud, no tracking.

<!-- Screenshots (dark theme, English): welcome.jpg, downloads.jpg, book.jpg, voices.jpg, export.jpg, settings.jpg -->

## What you need

- Windows 10/11 or Linux, 64-bit.
- About 8 GB of free disk space for the narrator and the voices (5.2 GB to download once).
- An NVIDIA graphics card makes narration fast. Without one the app still works, only slower.
- An internet connection only for the first download. After that the app works offline.

## 1. Install and first start

1. Run the installer and press **Next** until it finishes. The default choices suit almost everyone.
2. Start **VOXPrint AI Audiobook Builder** from the Start menu.
3. The app opens in the dark theme and in English. You can switch to the light theme or to Russian at any time in
   **Settings** (bottom left).

## 2. Download the narrator and the voices (once)

On the first start the app opens **Downloads** and says what narration needs.

1. Press **Download needed**. This fetches the narrator (about 4.5 GB) and the 12 ready voices (about 650 MB).
2. Wait until the bar is full. You can keep using the computer; a stopped download continues where it stopped.
3. Optional: tick **Russian narration (follows stress marks)** if you will narrate Russian books. It reads Russian more
   naturally and follows stress marks.

## 3. Make an audiobook in three steps

The **Book** page always shows one card at the top: **Next: ...** with the one button you need now.

1. **Choose the book.** Press **Choose the book…** and pick a text file: TXT, FB2, EPUB or Markdown. The app splits the
   book into chapters by itself.
2. **Choose who reads it.** In **Narrator voice** pick a voice and press **Listen** to hear it. Then press
   **Narrate the book**. This takes a while; you can use the computer meanwhile. If you stop, the next start continues
   where it stopped.
3. **Save the audiobook.** When all chapters are done, press **Save the audiobook…**. Choose **MP3** (plays everywhere)
   or **M4B** (audiobook players; keeps chapter marks).

To continue later: **Continue a book I started…** on the welcome screen, or **Open another book…** on the Book page.

## 4. The voices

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
