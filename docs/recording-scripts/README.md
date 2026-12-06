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
(recommended: an audiobook-style story about a night shift of two engineers, about 7 more minutes), **16-18 the tempo
blocks** (the same 14 sentences read unhurried, thoughtful and brisk), 19 optional "a bad day" story (mild colour words),
20 optional swearing, 21 optional terms, 22 the voice owner statement.

Reading time: blocks 1-18 about 25 min with one second after every line; optional blocks 19-21 about 4 min more. Plan
1.5 times that with breaks.

### The text is neutral (owner rule, 2026-12-06)

Anyone must be able to read the script. Emotions are there (joy, surprise, irritation, a question, enthusiasm), but
nothing is about human relationships, love, family or personal feelings: the style is technical literature and the
casual talk of specialists. `tools/check_script_coverage.py` fails on relationship words (mother, friend, love,
отец, друг, любовь and so on) outside the swearing block, whose set expressions are interjections, not about people.

### Tempo blocks 16-18: one voice, three tempos

The app narrates in three tempo modes: **Unhurried**, **Thoughtful** (default) and **Standard** (the brisk Audible
pace). Nothing is time-stretched: the voice learns how its reader really reads slower and faster. Blocks 16-18 are the
same sentences read three times:

| Block | Read it | Guide per line | Narration mode it teaches |
|---|---|---|---|
| 16 Unhurried / Неспешно | slowly and calmly, like a bedtime story; do not drag words, hold the comma pauses longer | RU 10 chars/s, EN 134 words/min of speech | Unhurried |
| 17 Thoughtful / Вдумчиво | the calm audiobook pace of the main blocks | RU 12.5 chars/s, EN 156 words/min | Thoughtful |
| 18 Brisk / Бодро | livelier, like a news presenter; every word still clear | RU 16 chars/s, EN 194 words/min | Standard |

Each line ends with a time guide such as `[≈ 9 s]` (not read aloud, removed from the transcripts). It is the line's
length at the block's tempo, pauses between lines excluded. No stopwatch is needed: what matters is that the three
blocks clearly differ. The splitter writes the tags of these clips to `tempo.csv`, measures the median speaking rate of
each block and prints `RE-READ: ...` when the unhurried or brisk block is less than 8 % away from the thoughtful one.
The app's training check (Training › Check) says the same. All other clips are tagged by their own rate against the
reader's median, so even a recording without blocks 16-18 gives the voice some tempo range.

### Swearing block 20 (optional)

Speech synthesis that never heard swearing pronounces it clumsily. Block 20 has common Russian мат / English swear
words, their forms and set expressions, from muttering to a sharp remark, aimed at machines and circumstances. Skip it
and nothing breaks: record and cut only the blocks you want (`--blocks 1-18`).

## How to record so training can use it

- Room: quiet and dead (curtains, soft furniture, no fan or air conditioner). Microphone a hand's width from the mouth,
  a little off axis. Same distance all session. No noise reduction, EQ or effects.
- Level: loud passages around -12 dBFS, peaks below -3 dBFS, no clipping.
- File: WAV or FLAC (no lossy compression), mono, 24 kHz or higher. The app converts everything to 24 kHz mono.
- Amount: training wants at least 20-25 minutes of clean speech (the first voices used about 25-30 minutes, 150 clips).
  Blocks 1-18 are enough; more is better.
- One second of silence after every line. Stumbled: stay silent two seconds and read the line again, then cut the
  failed take out in an editor (or record that block again).
- Record the voice owner statement (block 22) in a separate file. It is a plain spoken sentence ("My name is ...,
  today is ..., this is my own voice, and I give permission to use this recording for training a speech synthesis model")
  and says nothing about the app. Read it only if the voice is yours or you have the owner's permission. It is a record of
  what was said, not a contract and not legal advice. The splitter never uses it as training text.

## From one recording to a training folder

The app trains on a folder of short clips, each with a same-name `.txt` (or a `metadata.csv`). It does not cut a long
recording itself, and clips over 20 s are skipped. So:

    python scripts/split_recording.py --script docs/recording-scripts/Voxprint-RecordingScript-ru.txt \
        --audio my-recording.wav --blocks 1-18 --out my-voice-dataset

The tool needs no speech recognition: it takes the longest silences as the line boundaries and checks that the number of
speech runs equals the number of lines (exit code 2 and a report otherwise; nothing is written). Output is
`b05-03.wav` + `b05-03.txt` pairs (24 kHz mono, 0.15 s padding) and `tempo.csv` with the tempo tags of blocks 16-18. Then open the folder in the app's voice training. In the Windows install the scripts, PDFs and the splitter are under
`<install folder>\docs\recording-scripts` and `<install folder>\scripts`; run the splitter with the app's own Python
(`<install folder>\share\worker\.venv\Scripts\python.exe`) and ffmpeg on PATH.
Record each range of blocks into its own file and pass the same range with `--blocks` (for example a file with only blocks
5-11 gets `--blocks 5-11`).

## What changed in v8 (2026-12-06)

- Neutrality audit (owner rule t80u): lines about friends, family and someone "close and familiar" rewritten as
  colleagues, workers and technical scenes; the village story with a father and son (block 15) replaced by "The night
  shift", two engineers in a data centre (cooling, a failing disk, a power cut).
- New tempo blocks 16-18 with a time guide on every line; the splitter writes `tempo.csv` and checks the tempos.
- New optional swearing block 20 (owner request t81u). Old optional blocks 16-17 are now 19 and 21, the statement is 22.
- Tools find the statement, optional and tempo blocks by their header words, not by number.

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
ы щ ц ё ж ч ш, word length mix. EN: all 39 CMUdict phonemes (ARPAbet). The check exits 1 when something in the main blocks
is below its threshold (RU 4 occurrences per letter and pair, EN 8 per phoneme; counted in the main blocks without the
tempo blocks), when the tempo blocks differ in their sentences or lack a time guide, or when a relationship word appears
outside the swearing block.
