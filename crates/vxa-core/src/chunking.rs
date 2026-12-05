//! Sentence-aware text chunking for narration.
//!
//! Chapter text is split into sentences (`.` `!` `?` `…`, Russian quote aware)
//! and packed into chunks of at most `chunk_chars` characters. Chunks never
//! cut inside a word; an overlong sentence is split at `,` `;` `:` or spaces.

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
        } else if char_len(&current) + 1 + char_len(&sentence) <= chunk_chars {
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

/// Split a sentence that is longer than `max` at `,` `;` `:` boundaries,
/// then at spaces, never inside a word (unless a single word exceeds `max`).
pub fn split_long_sentence(sentence: &str, max: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut start = 0usize;
    for (i, ch) in sentence.char_indices() {
        if matches!(ch, ',' | ';' | ':') {
            pieces.push(sentence[start..=i].to_string());
            start = i + ch.len_utf8();
        }
    }
    pieces.push(sentence[start..].to_string());

    let mut out = Vec::new();
    let mut current = String::new();
    for piece in pieces {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        if char_len(piece) > max {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            out.extend(split_at_spaces(piece, max));
        } else if current.is_empty() {
            current = piece.to_string();
        } else if char_len(&current) + 1 + char_len(piece) <= max {
            current.push(' ');
            current.push_str(piece);
        } else {
            out.push(std::mem::take(&mut current));
            current = piece.to_string();
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn split_at_spaces(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if char_len(word) > max {
            // Last resort: a single word longer than the limit.
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            let mut rest = word;
            while char_len(rest) > max {
                let cut: String = rest.chars().take(max).collect();
                let cut_len = cut.len();
                out.push(cut);
                rest = &rest[cut_len..];
            }
            current = rest.to_string();
        } else if current.is_empty() {
            current = word.to_string();
        } else if char_len(&current) + 1 + char_len(word) <= max {
            current.push(' ');
            current.push_str(word);
        } else {
            out.push(std::mem::take(&mut current));
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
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

    #[test]
    fn empty_text_no_chunks() {
        assert!(chunk_text("  \n ", 100).is_empty());
    }
}
