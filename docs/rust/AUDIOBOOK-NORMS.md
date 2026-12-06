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

ACX's 9,300 words/hour is a mass-market planning figure (books built to be consumed quickly). The owner wants calm, immersive
reading (2026-12-06), so our band is slowed in the same proportion as the Russian bedtime/thoughtful-book rate below:
**PASS 115-135 wpm** finished (calm: 115-128); WARN 105-115 and 135-145; FAIL outside. No published English figure for
this slower style was found; the band is derived from the Russian one.

## Russian
| What | Number | Source |
|---|---|---|
| Prose, one finished hour | **45,000 characters with spaces** (= 750 per minute) | diktor Pavel Konstantinovsky (https://author.today/post/301873) |
| Same, another diktor | 45,000-47,000 per hour | Vadim Pugachev (https://author.today/post/554300) |
| Same, a studio | 47,000-50,000 per hour | studio "Bashnya" (http://www.studio.korf.ru/studio/_audio_book.php) |
| Slow genres (bedtime stories, spiritual books) | 32,000-35,000 per hour (530-585 per minute) | Konstantinovsky, same page |

Russian words are longer, so the studios count characters, not words. 750-830 characters per minute is about 105-120 words
per minute for our texts. Our default is the calm style, the rate studios use for bedtime stories and thoughtful books:
**PASS 530-650 cpm** (32,000-39,000 per hour; calm: 530-600); WARN 480-530 and 650-700; FAIL outside.

## Pauses
No published millisecond norm for sentence or paragraph pauses exists in ACX, APA or the Russian studio pages we found. So the
pause band is measured: 22 LibriVox single-reader chapters in EN and RU (`reports/tempo_all.tsv`, Whisper base word timestamps).
Median gaps of the human readers: after a sentence 700-810 ms EN (middle half of readers) and 600-755 ms RU, after a comma
350-450 ms, after a paragraph about 1,000-1,100 ms. Whisper timestamps read about 120 ms longer than the silence we insert,
so pauses that match ordinary human readers would be set near 600 ms. For calm reading the defaults are longer:
**sentence 750 ms, comma 380 ms, colon/dash 480 ms, paragraph 1300 ms, ellipsis 1.3x the sentence pause**.
A sample PASSES the pause check when its measured median sentence pause is between the human p25 and 1.5x the human p75 (calm reading may pause longer than average readers).

## Owner decision 2026-12-06 00:14
ACX's 155 wpm and the 45k chars/h studio prose rate serve fast consumption. VOXPrint targets unhurried, immersive listening: RU pass 530-650 cpm (32-39k chars/h, the studio slow-genre rate), EN pass 115-135 wpm (proportional to that, about 0.75 of ACX; not separately sourced). See work/new-voices/norms.json.
