//! QQ Music QRC word-by-word lyric parser (`[lineStart,lineDur]word(wStart,wDur)...`).

use meilox_model::{LyricLine, LyricSyllable, LyricVoice, LyricsDocument};

use crate::merge_lrc_translations;

/// Parses QRC word-level lyrics and optionally aligns an LRC translation track.
pub fn parse_qrc(qrc: &str, translation_lrc: Option<&str>, source_name: &str) -> LyricsDocument {
    let mut offset_ms: i64 = 0;
    let mut lines = Vec::new();

    for raw in qrc.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("[offset:")
            && let Some(val) = rest.strip_suffix(']')
            && let Ok(parsed) = val.trim().parse::<i64>()
        {
            offset_ms = parsed;
            continue;
        }

        let (voice, start_ms, dur_ms, body) = if let Some(rest) = trimmed.strip_prefix("[bg:") {
            let Some(close) = rest.find(']') else {
                continue;
            };
            let (s, d) = parse_pair(&rest[..close]).unwrap_or((0, 2_000));
            (LyricVoice::Background, s, d, &rest[close + 1..])
        } else if let Some(rest) = trimmed.strip_prefix('[') {
            let Some(close) = rest.find(']') else {
                continue;
            };
            let Some((s, d)) = parse_pair(&rest[..close]) else {
                continue;
            };
            (LyricVoice::Main, s, d, &rest[close + 1..])
        } else {
            continue;
        };

        let (text, syllables) = parse_qrc_syllables(body);
        if !text.trim().is_empty() {
            lines.push(LyricLine {
                start_ms,
                end_ms: start_ms.saturating_add(dur_ms),
                text,
                syllables,
                translation: None,
                romanization: None,
                voice,
            });
        }
    }

    if let Some(trans) = translation_lrc {
        merge_lrc_translations(&mut lines, trans);
    }

    LyricsDocument {
        source_name: source_name.to_owned(),
        is_word_by_word: lines.iter().any(|l| !l.syllables.is_empty()),
        offset_ms,
        lines,
    }
}

fn parse_pair(header: &str) -> Option<(u64, u64)> {
    let (a, b) = header.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse_qrc_syllables(body: &str) -> (String, Vec<LyricSyllable>) {
    let mut full_text = String::new();
    let mut syllables = Vec::new();
    let mut rest = body;

    while let Some(open) = rest.find('(') {
        let Some(close_rel) = rest[open..].find(')') else {
            break;
        };
        let close = open + close_rel;
        let word = &rest[..open];
        let timing = &rest[open + 1..close];
        if let Some((w_start, w_dur)) = parse_pair(timing) {
            syllables.push(LyricSyllable {
                start_ms: w_start,
                duration_ms: w_dur,
                text: word.to_owned(),
            });
            full_text.push_str(word);
        }
        rest = &rest[close + 1..];
    }

    (full_text, syllables)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn parses_qq_qrc_fixture_with_syllables_and_background_vocals() {
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lyrics/sample-qq.qrc");
        let raw = std::fs::read_to_string(&fixture).expect("read qrc fixture");
        let doc = parse_qrc(&raw, None, "qq-qrc");

        assert!(doc.is_word_by_word);
        assert_eq!(doc.lines.len(), 3);
        assert_eq!(doc.lines[0].text, "青い雫 瞳に舞う雪");
        assert_eq!(doc.lines[0].syllables.len(), 4);
        assert_eq!(doc.lines[1].voice, LyricVoice::Background);
        assert_eq!(doc.lines[1].text, "Lala");
        assert_eq!(doc.lines[2].text, "遥かティルナノーグ");
    }
}
