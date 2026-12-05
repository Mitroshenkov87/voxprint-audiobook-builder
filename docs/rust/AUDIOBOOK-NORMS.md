# Audiobook tempo and pause norms (what the samples are checked against)

Our rule: slowness must come from the *manner of reading* (training chapters, reference clip), never from stretching audio, so
`pace` stays 1.0. The numbers below say what "an audiobook pace" means. Same definitions for human readers and our narration
(`tools`-style script `scripts/tempo.py` in the voice-prep kit): **finished rate** = words (RU: characters with spaces) per
elapsed minute from the first to the last word, every pause included; **articulation rate** = words per minute of speech with
pauses of 250 ms or more taken out.

## English
| What | Number | Source |
|---|---|---|
| Finished audiobook rate | about 9,300 words per finished hour = **155 wpm** | ACX Help, "How long will my narrated audiobook be?" - "on average, most performers narrate about 9,300 words per hour" (https://help.acx.com/s/article/producing-and-recording-your-audiobook) |
| Range of audiobooks | **140-180 wpm** (reading aloud in the lab: 183) | Brysbaert 2019, J. Memory and Language 109, "How many words do we read per minute?" (a remark in the discussion, not a narrator survey) |
| Room tone at file start/end | 1-5 s, never more than 5 s | ACX audio submission requirements (https://help.acx.com/s/article/what-are-the-acx-audio-submission-requirements); file edges only |

Our band: **PASS 140-165 wpm** finished (calm half: 140-156); WARN 125-140 and 165-172; FAIL outside.

## Russian
| What | Number | Source |
|---|---|---|
| Prose, one finished hour | **45,000 characters with spaces** (= 750 per minute) | diktor Pavel Konstantinovsky (https://author.today/post/301873) |
| Same, another diktor | 45,000-47,000 per hour | Vadim Pugachev (https://author.today/post/554300) |
| Same, a studio | 47,000-50,000 per hour | studio "Bashnya" (http://www.studio.korf.ru/studio/_audio_book.php) |
| Slow genres (bedtime stories, spiritual books) | 32,000-35,000 per hour (530-585 per minute) | Konstantinovsky, same page |

Russian words are longer, so the studios count characters, not words. 750-830 characters per minute is about 105-120 words
per minute for our texts. Our band: **PASS 700-850 cpm** (calm half: 700-800); WARN 600-700 and 850-900; FAIL outside.

## Pauses
No published millisecond norm for sentence or paragraph pauses exists in ACX, APA or the Russian studio pages we found. So the
pause band is measured: 22 LibriVox single-reader chapters in EN and RU (`reports/tempo_all.tsv`, Whisper base word timestamps).
Median gaps of the human readers: after a sentence 700-810 ms EN (middle half of readers) and 600-755 ms RU, after a comma
350-450 ms, after a paragraph about 1,000-1,100 ms. Whisper timestamps read about 120 ms longer than the silence we insert,
so the defaults are **sentence 600 ms, comma 320 ms, colon 420 ms, paragraph 1000 ms**.
A sample PASSES the pause check when its measured median sentence pause lies in the human band.
