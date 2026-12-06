# Reading scripts for voice training

Two scripts for recording a voice to train in the app: Russian and English. Each comes as a plain TXT (the source),
and as PDFs in a white print theme and a dark screen theme.

| File | What |
|---|---|
| `Voxprint-RecordingScript-ru.txt`, `-en.txt` | the scripts (source of truth) |
| `Voxprint-RecordingScript-<lang>-print.pdf`, `-dark.pdf` | built from the TXT (text PDFs, no screenshots) |
| `build_script_pdf.py` | rebuilds the PDFs: `pip install weasyprint`, then `python docs/recording-scripts/build_script_pdf.py` |
| `../../scripts/split_recording.py` | cuts a long recording into per-line clips for training |
| `../../tools/check_script_coverage.py` | phoneme and intonation coverage of a script |

## Format

One line is one sentence. `[text in square brackets]` and `=== headers ===` are hints and are not read aloud.
An acute accent over a letter (for example RU сто́ит "costs" against стои́т "stands") marks the stress only in words
with two readings, and is not spoken. Only the words that really need it carry a mark: сто́ит, до́ма, ужé, замо́к/за́мок.
The marks are removed from the transcripts the splitter writes.

Blocks: 1 greeting, 2 a story, 3 numbers and dates, 4 smooth sentences for different sounds, 5 neutral, 6 calm, 7 joy,
8 sadness, 9 irritation, 10 surprise, 11 whisper and loud, 12-14 three short stories (dialogue included), 15 a book passage
(recommended: it is written like an audiobook, with dialogue and descriptions, about 8 more minutes), 16 optional "a bad
day" story (mild colour words, no swearing), 17 optional terms, 18 the voice owner statement.

Reading time: blocks 1-15 about 23 min (RU) / 26 min (EN) with one second after every line; optional blocks 16-17 about
2-3 min more. Plan 1.5 times that with breaks.

## How to record so training can use it

- Room: quiet and dead (curtains, soft furniture, no fan or air conditioner). Microphone a hand's width from the mouth,
  a little off axis. Same distance all session. No noise reduction, EQ or effects.
- Level: loud passages around -12 dBFS, peaks below -3 dBFS, no clipping.
- File: WAV or FLAC (no lossy compression), mono, 24 kHz or higher. The app converts everything to 24 kHz mono.
- Amount: training wants at least 20-25 minutes of clean speech (the first voices used about 25-30 minutes, 150 clips).
  Blocks 1-15 are enough; more is better.
- One second of silence after every line. Stumbled: stay silent two seconds and read the line again, then cut the
  failed take out in an editor (or record that block again).
- Record the voice owner statement (block 18) in a separate file. It is a plain spoken sentence ("My name is ...,
  today is ..., this is my own voice, and I give permission to use this recording for training a speech synthesis model")
  and says nothing about the app. Read it only if the voice is yours or you have the owner's permission. It is a record of
  what was said, not a contract and not legal advice. The splitter never uses it as training text.

## From one recording to a training folder

The app trains on a folder of short clips, each with a same-name `.txt` (or a `metadata.csv`). It does not cut a long
recording itself, and clips over 20 s are skipped. So:

    python scripts/split_recording.py --script docs/recording-scripts/Voxprint-RecordingScript-ru.txt \
        --audio my-recording.wav --blocks 1-15 --out my-voice-dataset

The tool needs no speech recognition: it takes the longest silences as the line boundaries and checks that the number of
speech runs equals the number of lines (exit code 2 and a report otherwise; nothing is written). Output is
`b05-03.wav` + `b05-03.txt` pairs (24 kHz mono, 0.15 s padding). Then open the folder in the app's voice training. In the Windows install the scripts, PDFs and the splitter are under
`<install folder>\docs\recording-scripts` and `<install folder>\scripts`; run the splitter with the app's own Python
(`<install folder>\share\worker\.venv\Scripts\python.exe`) and ffmpeg on PATH.
Record each range of blocks into its own file and pass the same range with `--blocks` (for example a file with only blocks
5-11 gets `--blocks 5-11`).

## What changed against the v6 texts from the old Python app

- Removed the app-specific mentions (Train window, consent parser, manual, tests) and the three-level consent sentences
  that belonged to the old consent feature; block 18 is now one plain statement.
- Dated examples refreshed (dates in 2027, releases in November/April); the "sixth version of this text" line removed;
  the neutral block no longer describes a program window and reads like news instead.
- A book-style passage (block 15) added, because 15 minutes of main text is short for training and the target use is
  audiobooks. Blocks 15-17 of v6 are now 16-18.
- Extra lines for soft ф and х (RU), the sound ZH (EN), and short question/exclamation lines for intonation.
- German dropped: the app trains Russian and English voices only.

## Coverage (tools/check_script_coverage.py)

    python tools/check_script_coverage.py docs/recording-scripts/Voxprint-RecordingScript-ru.txt
    pip install cmudict && python tools/check_script_coverage.py docs/recording-scripts/Voxprint-RecordingScript-en.txt

RU: every letter, every hard and soft consonant pair (б в г д з к л м н п р с т ф х with а о у ы э and я ё ю и е),
ы щ ц ё ж ч ш, word length mix. EN: all 39 CMUdict phonemes (ARPAbet). The check exits 1 when something in blocks 1-15
is below its threshold (RU 4 occurrences per letter and pair, EN 8 per phoneme).
