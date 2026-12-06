# Train your own voice: recording and training guide

The app can learn a voice (yours, or a relative's with their permission) from about half an hour of reading aloud, and
then read any book with it. You read a ready text, give the recording to the app, and press one button. All settings
are chosen for you.


## What you need

- A microphone: a USB microphone, a headset, or a modern phone's voice recorder.
- A quiet room and about 40 minutes with breaks.
- For training: a computer with an NVIDIA graphics card (GeForce RTX 3060 or newer). Training usually takes 5 to 20
  minutes (a fast card needs only a few; an older one takes longer). You can record on any computer or phone and train on another one.

## Step 0. Record the reading script

1. Open **Training** in the app and press **Open the reading script**. There is a Russian and an English script, each as
   a PDF to print or read on screen.
2. Read it aloud from the first block, one sentence after another. After every sentence stay silent for about one
   second. That is how the app finds where each sentence ends.
3. Text in [square brackets] and the === block titles === are hints. Do not read them.
4. Reading blocks 1 to 18 takes about 25 minutes. That is enough. Blocks 19 to 21 are optional, and so is block 20,
   which has swear words. Skip it if you like; nothing breaks.
5. Stumbled? Stay silent for two seconds and read the sentence again. A few slips do no harm.

Good sound, simply:

- Close the window, switch off fans, air conditioning and music. Curtains and soft furniture help.
- Hold the microphone about a hand's width from your mouth, and keep that distance the whole time.
- Speak in your normal, calm reading voice. Don't act, don't whisper (except where the script asks).
- Save as WAV or FLAC if your recorder offers it. MP3 or M4A also work once the audio converter is
  installed (on Windows: **Downloads** > **Audio converter (ffmpeg)**).
- One long file is fine. Several files are fine too; the app joins them in name order.

The last block, the voice owner statement, is recorded only if the voice is yours or you have the owner's permission.

## The five steps in the app

Video: training a voice (the long wait is sped up; the voice reads Russian at the end).

<video controls preload="metadata" width="720" poster="../media/train-poster.jpg">
  <source src="../media/train.mp4" type="video/mp4">
  <source src="../media/train.webm" type="video/webm">
  <a href="../media/train.mp4"><img src="../media/train-poster.jpg" width="720" alt="Video: training a voice (the long wait is sped up; the voice reads Russian at the end)."></a>
</video>

### 1. Your recording

![Step 1: your recording](../media/wizard-1-recording.jpg)

Press **Choose recording…** and pick your file (or several files, or a folder). You can also drag the files into the
window. Press **Next**.

### 2. About the voice

![Step 2: about the voice](../media/wizard-2-about.jpg)

Type a **Name of the voice** (for example "My voice"), choose **Gender** and the **Language of the recording**. You can
change the name later. Press **Next: check the recording**.

### 3. Check

![Step 3: check](../media/wizard-3-check.jpg)

The app listens to the recording and compares it with the script. This takes a minute or two. Then it tells you, in
plain words, what it found:

- green lines: all is well, for example "Sound quality is good";
- yellow lines: worth knowing, but training will work;
- red lines: the recording needs another take, and the line says how to fix it (closer to the microphone, a quieter
  room, and so on).

Fix and press **Check again**, or press **Use it anyway** to train on this recording even so. If all is well, press
**Next: train**.

### 4. Train

![Step 4: train](../media/wizard-4-train.jpg)

![Training in progress](../media/train-progress.jpg)

Press **Train the voice**. A bar shows the progress, the time spent and about how much is left. You can keep using the
computer; just leave the app open. **Stop** ends the training; nothing is kept from a stopped run, so **Train the voice** starts again from the beginning.

### 5. Listen

![Step 5: listen](../media/wizard-5-listen.jpg)

![Your new voice in Voices](../media/voices-new.jpg)

When the voice is ready, the app saves it under **Voices** and plays a short sample. Press **Listen**, then **Done**.
The new voice now appears in the book's **Narrator voice** list. **Train another voice** starts again from step 1.

## Typical mistakes

| What the app says | What to do |
|---|---|
| The recording does not match the reading script | Read the script from the first block, one sentence after another, with a short pause after each. |
| Only N minutes of speech were found | Read the whole script: about 25 minutes of speech are needed. |
| A lot of background noise | Record again in a quieter room: close the window, switch off fans and music. |
| The recording is very quiet | Hold the microphone closer (a hand's width from the mouth) and record again. |
| Some loud places are distorted | Speak a little further from the microphone or turn its level down. |
| Training needs an NVIDIA graphics card | Train on a computer with an NVIDIA card, then copy the voice over (Voices > Add voice…). |
| The graphics card ran out of memory | Close games and other heavy programs and press Train again. |

## Sharing a voice

**Voices > Open voices folder** shows the voice file (a zip). Another VOXPrint user imports it with **Add voice…**.
Share only voices whose owner agrees.

## Planned, not implemented yet

- **Voice speed modes.** The script has three blocks with the same sentences read unhurried, calm and brisk (16 to 18).
  Today the voice reads at its natural pace: the narration model has no rate control. The blocks are kept so your
  recording is ready if a future model brings speed modes.
- **Finer voice settings.**

## Command line

The same five steps from a terminal (`voxprint-audiobook`; on Windows `voxprint-audiobook.exe` in the `bin` folder of the
install folder). Training needs a project folder: create one first (any name). Add `--help` to any command, `--json` for
machine-readable output.

    voxprint-audiobook project create ~/Voices/my-voice-work --title "My voice work"

**1. Your recording and 3. Check.** `training prepare` cuts one long file (or several files in reading order, or a
folder) into sentences, compares it with the reading script and prints the same plain check as the app:

    voxprint-audiobook --project ~/Voices/my-voice-work training prepare my-reading.flac --language en --out ~/Voices/my-clips
    voxprint-audiobook --project ~/Voices/my-voice-work training prepare part1.wav part2.wav --language en --out ~/Voices/my-clips

`--language` is the language of the reading script (`en` or `ru`). The command stops with a plain message when the
recording needs another take; **Use it anyway** is `--force`, which writes the clips even then:

    voxprint-audiobook --project ~/Voices/my-voice-work training prepare my-reading.flac --language en --out ~/Voices/my-clips --force

**2. About the voice and 4. Train.**

    voxprint-audiobook --project ~/Voices/my-voice-work training config --dataset ~/Voices/my-clips --voice-name "My voice" --gender female --language en
    voxprint-audiobook --project ~/Voices/my-voice-work training start --dry-run     # only checks and prints the plan
    voxprint-audiobook --project ~/Voices/my-voice-work training start
    voxprint-audiobook --project ~/Voices/my-voice-work training status

Training needs an NVIDIA card. A stopped training is not resumed: `training start` begins again.

**5. Listen and use.** The finished voice is in the list; play a sample and use it:

    voxprint-audiobook voice list
    voxprint-audiobook voice preview my-voice --text "Hello, this is my new voice." --out sample.wav
    voxprint-audiobook --project my-book voice pick my-voice

**Share a voice.**

    voxprint-audiobook voice import their-voice.zip

On Windows write paths like `C:\Users\you\Documents\my-reading.flac`.

**For experienced users.** `scripts/split_recording.py` cuts a long recording into per-sentence clips without the app (see
`docs/recording-scripts/README.md`); the app's Training page accepts the resulting folder too.

**Not available in the terminal:** **Open the reading script** (open the PDF in `docs\recording-scripts` of the install
folder, or `docs/recording-scripts` in the source tree), dragging files into the window, and the **Stop** button
(press Ctrl+C in the terminal to stop the run).
