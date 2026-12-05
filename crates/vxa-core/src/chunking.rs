//! Sentence-aware text chunking for narration.
//!
//! Chapter text is split into sentences (`.` `!` `?` `…`, Russian quote aware)
//! and packed into chunks of at most `chunk_chars` characters. Chunks never
//! cut inside a word. A sentence is only cut when it alone exceeds the limit,
//! and then at the strongest punctuation that fits (`;` `:` dash, then `,`,
//! then a space). A short sentence is not packed onto an already long chunk:
//! the model tends to drop a short tail after a long text.
//!
//! Every chunk carries the pause that follows it, chosen by the punctuation
//! the chunk ends with (see [`Pause`]).

fn is_terminator(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…')
}

fn is_closing_quote(c: char) -> bool {
    matches!(c, '"' | '\'' | '»' | '”' | '’' | ')' | ']')
}

/// Split text into sentences. A terminator ends a sentence only when followed
/// by whitespace (or end of text), so decimals and abbreviations like "т.д."
/// survive. Closing quotes after a terminator belong to the same sentence.
pub fn split_sentences(text: &str) -> Vec<String> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        let (_, ch) = chars[i];
        if !is_terminator(ch) {
            i += 1;
            continue;
        }
        // Consume the run of terminators and closing quotes after this one.
        let mut j = i + 1;
        while j < chars.len() && (is_terminator(chars[j].1) || is_closing_quote(chars[j].1)) {
            j += 1;
        }
        if j >= chars.len() {
            push_sentence(&mut out, text, start, text.len());
            start = text.len();
            break;
        }
        if is_ellipsis_run(&chars[i..j]) && continues_after(&chars[j..]) {
            // "Он... ушёл": the sentence goes on after the ellipsis.
            i = j;
            continue;
        }
        if chars[j].1.is_whitespace() {
            push_sentence(&mut out, text, start, chars[j].0);
            let mut k = j;
            while k < chars.len() && chars[k].1.is_whitespace() {
                k += 1;
            }
            start = if k < chars.len() {
                chars[k].0
            } else {
                text.len()
            };
            i = k;
        } else {
            // Not a boundary (e.g. "3.14", "word.Next"); keep scanning.
            i += 1;
        }
    }
    if start < text.len() {
        push_sentence(&mut out, text, start, text.len());
    }
    out
}

/// A run like `...` or `…` (optionally with closing quotes), not `.` or `?!`.
fn is_ellipsis_run(run: &[(usize, char)]) -> bool {
    let terminators = || run.iter().filter(|(_, c)| is_terminator(*c));
    terminators().any(|(_, c)| *c == '…')
        || (terminators().all(|(_, c)| *c == '.') && terminators().count() >= 2)
}

/// After an ellipsis: the text carries on when the next word starts with a
/// lowercase letter or a dash.
fn continues_after(rest: &[(usize, char)]) -> bool {
    match rest.iter().find(|(_, c)| !c.is_whitespace()) {
        Some((_, c)) => c.is_lowercase() || matches!(c, '-' | '–' | '—'),
        None => false,
    }
}

fn push_sentence(out: &mut Vec<String>, text: &str, start: usize, end: usize) {
    let sentence = text[start..end].trim();
    if !sentence.is_empty() {
        out.push(sentence.to_string());
    }
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// Pack sentences into chunks of at most `chunk_chars` characters.
pub fn chunk_text(text: &str, chunk_chars: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for sentence in split_sentences(text) {
        if char_len(&sentence) > chunk_chars {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
            }
            chunks.extend(split_long_sentence(&sentence, chunk_chars));
        } else if current.is_empty() {
            current = sentence;
        } else if char_len(&current) + 1 + char_len(&sentence) <= chunk_chars
            && !(char_len(&sentence) < SHORT_SENTENCE && char_len(&current) >= LONG_CHUNK)
        {
            current.push(' ');
            current.push_str(&sentence);
        } else {
            chunks.push(std::mem::take(&mut current));
            current = sentence;
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

/// How long to stay silent after a chunk, by what the chunk ends with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    /// The chunk was cut between words (no punctuation): a breath.
    Soft,
    /// After a comma.
    Comma,
    /// After a colon, semicolon or dash.
    Colon,
    /// After the end of a sentence.
    Sentence,
    /// After `...` / `…` that ended a sentence.
    Ellipsis,
    /// After the last chunk of a paragraph.
    Paragraph,
}

/// Silence after a cut between words, milliseconds.
pub const SOFT_MS: u32 = 120;
/// Silence after a comma, milliseconds.
pub const COMMA_MS: u32 = 250;
/// Silence after a colon, semicolon or dash, milliseconds.
pub const COLON_MS: u32 = 350;

impl Pause {
    /// Pause length in milliseconds for the user's sentence and paragraph
    /// settings. Comma, colon and soft pauses never exceed the sentence pause;
    /// `...` is 1.3 times the sentence pause.
    pub fn ms(self, sentence_ms: u32, paragraph_ms: u32) -> u32 {
        match self {
            Pause::Soft => SOFT_MS.min(sentence_ms),
            Pause::Comma => COMMA_MS.min(sentence_ms),
            Pause::Colon => COLON_MS.min(sentence_ms),
            Pause::Sentence => sentence_ms,
            Pause::Ellipsis => sentence_ms * 13 / 10,
            Pause::Paragraph => paragraph_ms,
        }
    }
}

/// The pause a chunk of text asks for, from its last punctuation (closing
/// quotes and brackets are skipped). A paragraph end is decided by the caller.
pub fn trailing_pause(text: &str) -> Pause {
    let trimmed = text.trim_end().trim_end_matches(is_closing_quote);
    let mut tail = trimmed.chars().rev();
    match (tail.next(), tail.next()) {
        (Some('…'), _) => Pause::Ellipsis,
        (Some('.'), Some('.')) => Pause::Ellipsis,
        (Some('.' | '!' | '?'), _) => Pause::Sentence,
        (Some(','), _) => Pause::Comma,
        (Some(';' | ':' | '—' | '–'), _) => Pause::Colon,
        _ => Pause::Soft,
    }
}

/// One synthesis chunk and the pause that follows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub text: String,
    pub pause_after: Pause,
}

/// Chunk a chapter paragraph by paragraph (blank-line separated): chunks never
/// cross a paragraph, and the last chunk of each paragraph carries the longer
/// paragraph pause.
pub fn chunk_paragraphs(text: &str, chunk_chars: usize) -> Vec<Chunk> {
    let mut out = Vec::new();
    for paragraph in split_paragraphs(text) {
        let pieces = chunk_text(&paragraph, chunk_chars);
        let count = pieces.len();
        for (i, piece) in pieces.into_iter().enumerate() {
            out.push(Chunk {
                pause_after: if i + 1 == count {
                    Pause::Paragraph
                } else {
                    trailing_pause(&piece)
                },
                text: piece,
            });
        }
    }
    out
}

/// Split on blank lines; a blank line is an empty or whitespace-only line.
pub fn split_paragraphs(text: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                paragraphs.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(line.trim());
        }
    }
    if !current.is_empty() {
        paragraphs.push(current.join(" "));
    }
    paragraphs
}

/// A sentence shorter than this (characters) is not packed onto a long chunk.
pub const SHORT_SENTENCE: usize = 40;
/// A chunk of at least this many characters counts as long for that rule.
pub const LONG_CHUNK: usize = 60;

/// How strongly a break after this punctuation separates the thought.
fn break_rank(c: char) -> u8 {
    match c {
        ';' | ':' | '—' | '–' => 3,
        ',' => 2,
        _ => 0,
    }
}

/// Split a sentence that is longer than `max`: at the strongest punctuation
/// that fits (`;` `:` dash > `,` > space), the latest one of that strength,
/// never inside a word (unless a single word exceeds `max`).
pub fn split_long_sentence(sentence: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    let mut chars: Vec<char> = sentence.trim().chars().collect();
    let mut out = Vec::new();
    while chars.len() > max {
        // Candidate cuts: (left length, rank). Punctuation stays on the left.
        let mut best: Option<(usize, u8)> = None;
        let floor = (max / 3).max(8);
        for min_left in [floor, 1] {
            for i in 0..chars.len().min(max + 1) {
                let next_is_space = chars.get(i + 1).is_none_or(|c| c.is_whitespace());
                let (left, rank) = if chars[i].is_whitespace() {
                    (i, 1)
                } else if next_is_space && break_rank(chars[i]) > 0 {
                    (i + 1, break_rank(chars[i]))
                } else {
                    continue;
                };
                if left < min_left || left > max {
                    continue;
                }
                if best.is_none_or(|(l, r)| rank > r || (rank == r && left > l)) {
                    best = Some((left, rank));
                }
            }
            if best.is_some() {
                break;
            }
        }
        let cut = best.map_or(max, |(left, _)| left); // a word longer than max: hard cut
        let piece: String = chars[..cut].iter().collect();
        out.push(piece.trim().to_string());
        let rest = chars[cut..]
            .iter()
            .skip_while(|c| c.is_whitespace())
            .copied()
            .collect();
        chars = rest;
    }
    let tail: String = chars.iter().collect();
    if !tail.trim().is_empty() {
        out.push(tail.trim().to_string());
    }
    out.retain(|p| !p.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_basic() {
        let s = split_sentences("Привет. Как дела? Отлично!");
        assert_eq!(s, vec!["Привет.", "Как дела?", "Отлично!"]);
    }

    #[test]
    fn sentences_russian_quotes() {
        let s = split_sentences("Он сказал: «Привет!» И ушёл.");
        assert_eq!(s, vec!["Он сказал: «Привет!»", "И ушёл."]);
        let s = split_sentences("Она спросила: «Ты идёшь?» — Да.");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], "Она спросила: «Ты идёшь?»");
    }

    #[test]
    fn decimals_and_ellipsis() {
        let s = split_sentences("Цена 3.14 руб. Дорого...");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], "Цена 3.14 руб.");
        assert_eq!(s[1], "Дорого...");
        let s = split_sentences("Многоточие… И дальше.");
        assert_eq!(s, vec!["Многоточие…", "И дальше."]);
    }

    #[test]
    fn ellipsis_inside_a_sentence_does_not_split() {
        let s = split_sentences("Он... ушёл. Она… и тоже. Всё... Конец.");
        assert_eq!(s, vec!["Он... ушёл.", "Она… и тоже.", "Всё...", "Конец."]);
        let s = split_sentences("Он замолчал... — Ну?");
        assert_eq!(s, vec!["Он замолчал... — Ну?"]);
        // A plain full stop before a lowercase word still ends the sentence.
        assert_eq!(split_sentences("т. д. и так").len(), 3);
    }

    #[test]
    fn paragraphs_get_the_long_pause() {
        let text = "Раз два три. Четыре.\n\nПять шесть.\n  \nСемь.";
        let chunks = chunk_paragraphs(text, 12);
        let kinds: Vec<Pause> = chunks.iter().map(|c| c.pause_after).collect();
        assert_eq!(chunks[0].text, "Раз два три.");
        assert_eq!(kinds[0], Pause::Sentence);
        assert_eq!(*kinds.last().unwrap(), Pause::Paragraph);
        assert_eq!(
            chunks
                .iter()
                .filter(|c| c.pause_after == Pause::Paragraph)
                .count(),
            3
        );
        assert!(chunks.iter().all(|c| !c.text.contains('\n')));
    }

    #[test]
    fn packing_respects_limit() {
        let text = "Раз два три. Четыре пять шесть. Семь восемь девять.";
        let chunks = chunk_text(text, 30);
        assert!(chunks.len() > 1);
        for c in &chunks {
            assert!(c.chars().count() <= 30, "chunk too long: {c:?}");
        }
        let joined = chunks.join(" ");
        assert_eq!(joined, text);
    }

    #[test]
    fn overlong_sentence_split_at_clauses() {
        let sentence = "раз, два, три, четыре, пять, шесть, семь, восемь.";
        let parts = split_long_sentence(sentence, 12);
        assert!(parts.len() > 1);
        for p in &parts {
            assert!(p.chars().count() <= 12, "part too long: {p:?}");
        }
        assert_eq!(
            parts.concat().replace(' ', "").len(),
            sentence.replace(' ', "").len()
        );
    }

    #[test]
    fn never_cuts_inside_a_word() {
        let text = "слово другой третье четвёртое пятое.";
        let chunks = chunk_text(text, 10);
        for c in &chunks {
            assert!(c.chars().count() <= 10);
            assert!(!c.starts_with(' ') && !c.ends_with(' '));
        }
        // Every word survives intact.
        for word in ["слово", "другой", "третье", "четвёртое", "пятое."]
        {
            assert!(chunks.iter().any(|c| c.contains(word)), "lost {word}");
        }
    }

    #[test]
    fn single_overlong_word_hard_split() {
        let parts = split_long_sentence("abcdefghijklmnopqrst", 5);
        assert_eq!(parts, vec!["abcde", "fghij", "klmno", "pqrst"]);
    }

    const CLOCK: &str = "Если вы слышите мой голос... значит, часы остановились. Не пугайтесь: так бывает раз в год. Заводной ключ я спрятал в этом сундуке и запер на четыре замка: Силы, Веры в себя, Любопытства... и Смелости. Коды от замков хранят кристаллы времени, а кристаллы стерегут хранители в четырёх комнатах этого дома. Они отдадут кристалл только тому, кто докажет, что это качество в нём есть. Нужны настоящие детективы. Найдите кристаллы, откройте сундук и заведите часы. Время ждёт вас...";

    #[test]
    fn clock_text_is_cut_between_sentences_first() {
        let chunks = chunk_paragraphs(CLOCK, 100);
        for c in &chunks {
            assert!(c.text.chars().count() <= 100, "too long: {:?}", c.text);
        }
        // The short sentence starts a chunk instead of trailing the long one before it.
        assert!(
            chunks
                .iter()
                .any(|c| c.text.starts_with("Нужны настоящие детективы."))
        );
        assert!(
            chunks
                .iter()
                .any(|c| c.text.ends_with("Не пугайтесь: так бывает раз в год."))
        );
        // The long sentence is cut at the colon, not in the middle of the list.
        assert!(
            chunks
                .iter()
                .any(|c| c.text.ends_with("на четыре замка:") && c.pause_after == Pause::Colon)
        );
        assert!(
            chunks
                .iter()
                .any(|c| c.text == "Силы, Веры в себя, Любопытства... и Смелости.")
        );
        // The long sentence with no colon is cut at its comma.
        assert!(
            chunks
                .iter()
                .any(|c| c.text == "Коды от замков хранят кристаллы времени,"
                    && c.pause_after == Pause::Comma)
        );
        // A short last sentence is not merged onto the long one before it.
        let last = chunks.last().unwrap();
        assert_eq!(last.text, "Время ждёт вас...");
        assert_eq!(last.pause_after, Pause::Paragraph);
    }

    #[test]
    fn long_sentence_prefers_the_strongest_break_that_fits() {
        let s =
            "Он сказал, что придёт вечером, но передумал: дождь лил весь день, и дорога размокла.";
        let parts = split_long_sentence(s, 50);
        assert_eq!(parts[0], "Он сказал, что придёт вечером, но передумал:");
        assert!(parts.iter().all(|p| p.chars().count() <= 50));
        assert_eq!(parts.join(" "), s);
    }

    #[test]
    fn a_short_sentence_is_not_packed_onto_a_long_chunk() {
        let long = "Коды от замков хранят кристаллы времени, а кристаллы стерегут хранители в комнатах дома.";
        let text = format!("{long} Нужны настоящие детективы.");
        let chunks = chunk_text(&text, 220);
        assert_eq!(
            chunks,
            vec![long.to_string(), "Нужны настоящие детективы.".to_string()]
        );
        // Two short sentences still share a chunk.
        assert_eq!(chunk_text("Раз. Два. Три.", 220), vec!["Раз. Два. Три."]);
    }

    #[test]
    fn the_pause_follows_the_punctuation_at_the_join() {
        assert_eq!(trailing_pause("Привет."), Pause::Sentence);
        assert_eq!(trailing_pause("Он сказал: «Идём?»"), Pause::Sentence);
        assert_eq!(trailing_pause("Раз, два,"), Pause::Comma);
        assert_eq!(trailing_pause("Замка:"), Pause::Colon);
        assert_eq!(trailing_pause("Дальше —"), Pause::Colon);
        assert_eq!(trailing_pause("Подожди..."), Pause::Ellipsis);
        assert_eq!(trailing_pause("Подожди…»"), Pause::Ellipsis);
        assert_eq!(trailing_pause("слово другое"), Pause::Soft);
        // The user's two settings drive the long ones; the short ones never exceed them.
        assert_eq!(Pause::Sentence.ms(800, 1200), 800);
        assert_eq!(Pause::Paragraph.ms(800, 1200), 1200);
        assert_eq!(Pause::Ellipsis.ms(800, 1200), 1040);
        assert_eq!(Pause::Comma.ms(800, 1200), COMMA_MS);
        assert_eq!(Pause::Colon.ms(800, 1200), COLON_MS);
        assert_eq!(Pause::Comma.ms(100, 1200), 100);
    }

    #[test]
    fn empty_text_no_chunks() {
        assert!(chunk_text("  \n ", 100).is_empty());
    }
}
