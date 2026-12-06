# Train your own voice: recording and training guide

The app can learn a voice (yours, or a relative's with their permission) from about half an hour of reading aloud, and
then read any book with it. You read a ready text, give the recording to the app, and press one button. All settings
are chosen for you.

<!-- Screenshots (dark theme, English): wizard-1-recording.jpg, wizard-2-about.jpg, wizard-3-check.jpg,
     wizard-4-train.jpg, wizard-5-listen.jpg -->

## What you need

- A microphone: a USB microphone, a headset, or a modern phone's voice recorder.
- A quiet room and about 40 minutes with breaks.
- For training: a computer with an NVIDIA graphics card (GeForce RTX 3060 or newer). Training usually takes 30 to 90
  minutes. You can record on any computer or phone and train on another one.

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
- Save as WAV or FLAC if your recorder offers it. MP3 or M4A also work.
- One long file is fine. Several files are fine too; the app joins them in name order.

The last block, the voice owner statement, is recorded only if the voice is yours or you have the owner's permission.

## The five steps in the app

### 1. Your recording

Press **Choose recording…** and pick your file (or several files, or a folder). You can also drag the files into the
window. Press **Next**.

### 2. About the voice

Type a **Name of the voice** (for example "My voice"), choose **Gender** and the **Language of the recording**. You can
change the name later. Press **Next: check the recording**.

### 3. Check

The app listens to the recording and compares it with the script. This takes a minute or two. Then it tells you, in
plain words, what it found:

- green lines: all is well, for example "Sound quality is good";
- yellow lines: worth knowing, but training will work;
- red lines: the recording needs another take, and the line says how to fix it (closer to the microphone, a quieter
  room, and so on).

Fix and press **Check again**, or press **Use it anyway** to train on this recording even so. If all is well, press
**Next: train**.

### 4. Train

Press **Train the voice**. A bar shows the progress, the time spent and about how much is left. You can keep using the
computer; just leave the app open. **Stop** pauses the training, and the next start continues from where it stopped.

### 5. Listen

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
