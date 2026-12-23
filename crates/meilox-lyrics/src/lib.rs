//! Independent multi-source lyric parsing and word-by-word timeline resolution.
//!
//! Supports:
//! - AMLL / Apple Music TTML (`parse_ttml`)
//! - NetEase YRC word-by-word (`parse_yrc`)
//! - QQ Music QRC word-by-word (`parse_qrc`)
//! - Standard & translated LRC (`parse_lrc`)
//! - Auto-detection (`parse_auto`) + interlude gap detection (`is_in_interlude`)

pub mod qrc;
pub mod ttml;

pub use qrc::parse_qrc;
pub use ttml::{parse_ttml, parse_ttml_time_ms};

use meilox_model::{LyricLine, LyricSyllable, LyricVoice, LyricsDocument};

/// Auto-detects TTML, YRC, QRC, or LRC format and parses it into a unified `LyricsDocument`.
pub fn parse_auto(raw: &str, translation_lrc: Option<&str>, source_name: &str) -> LyricsDocument {
    if raw.contains("http://www.w3.org/ns/ttml") || raw.contains("<tt ") {
        return parse_ttml(raw, source_name);
    }
    let looks_like_netease_yrc = raw.lines().any(|line| {
        let t = line.trim();
        t.starts_with('[') && t.contains("](")
    });
    if looks_like_netease_yrc {
        return parse_yrc(raw, translation_lrc, source_name);
    }
    let looks_like_qq_qrc = raw.lines().any(|line| {
        let t = line.trim();
        t.starts_with('[') && t.contains(',') && t.contains('(') && t.ends_with(')')
    });
    if looks_like_qq_qrc {
        return parse_qrc(raw, translation_lrc, source_name);
    }
    parse_lrc(raw, translation_lrc, source_name)
}

/// Parses standard LRC lyrics (including optional translation & romanization LRC alignment).
pub fn parse_lrc(lrc: &str, translation_lrc: Option<&str>, source_name: &str) -> LyricsDocument {
    parse_lrc_with_romaji(lrc, translation_lrc, None, source_name)
}

/// Parses standard LRC lyrics with both translation and romanization alignment.
pub fn parse_lrc_with_romaji(
    lrc: &str,
    translation_lrc: Option<&str>,
    romanization_lrc: Option<&str>,
    source_name: &str,
) -> LyricsDocument {
    let mut lines = parse_lrc_raw(lrc);
    if let Some(trans_raw) = translation_lrc {
        merge_lrc_translations(&mut lines, trans_raw);
    }
    if let Some(romaji_raw) = romanization_lrc {
        merge_lrc_romanizations(&mut lines, romaji_raw);
    }

    LyricsDocument {
        source_name: source_name.to_owned(),
        is_word_by_word: false,
        offset_ms: 0,
        lines,
    }
}

/// Parses NetEase YRC word-by-word lyrics (`[lineStart,lineDuration](wordStart,wordDur,0)text...`).
pub fn parse_yrc(yrc: &str, translation_lrc: Option<&str>, source_name: &str) -> LyricsDocument {
    parse_yrc_with_romaji(yrc, translation_lrc, None, source_name)
}

/// Parses NetEase YRC word-by-word lyrics with translation and romanization alignment.
pub fn parse_yrc_with_romaji(
    yrc: &str,
    translation_lrc: Option<&str>,
    romanization_lrc: Option<&str>,
    source_name: &str,
) -> LyricsDocument {
    let mut lines = Vec::new();
    for raw in yrc.lines() {
        let trimmed = raw.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close_bracket) = trimmed.find(']') else {
            continue;
        };
        let header = &trimmed[1..close_bracket];
        let mut header_parts = header.split(',');
        let (Some(raw_start), Some(raw_duration)) = (header_parts.next(), header_parts.next())
        else {
            continue;
        };
        let (Ok(start_ms), Ok(dur_ms)) = (raw_start.parse::<u64>(), raw_duration.parse::<u64>())
        else {
            continue;
        };

        let body = &trimmed[close_bracket + 1..];
        let mut syllables = Vec::new();
        let mut full_text = String::new();
        let mut rest = body;

        while let Some(open_paren) = rest.find('(') {
            let Some(close_paren) = rest[open_paren..].find(')') else {
                break;
            };
            let close_idx = open_paren + close_paren;
            let meta = &rest[open_paren + 1..close_idx];
            let after_meta = &rest[close_idx + 1..];
            let next_open = after_meta.find('(').unwrap_or(after_meta.len());
            let word_text = &after_meta[..next_open];

            let mut meta_parts = meta.split(',');
            if let (Some(ws), Some(wd)) = (meta_parts.next(), meta_parts.next())
                && let (Ok(w_start), Ok(w_dur)) = (ws.parse::<u64>(), wd.parse::<u64>())
            {
                syllables.push(LyricSyllable {
                    start_ms: w_start,
                    duration_ms: w_dur,
                    text: word_text.to_owned(),
                });
                full_text.push_str(word_text);
            }
            rest = &after_meta[next_open..];
        }

        if !full_text.trim().is_empty() {
            lines.push(LyricLine {
                start_ms,
                end_ms: start_ms.saturating_add(dur_ms),
                text: full_text,
                syllables,
                translation: None,
                romanization: None,
                voice: LyricVoice::Main,
            });
        }
    }

    if let Some(trans_raw) = translation_lrc {
        merge_lrc_translations(&mut lines, trans_raw);
    }
    if let Some(romaji_raw) = romanization_lrc {
        merge_lrc_romanizations(&mut lines, romaji_raw);
    }

    LyricsDocument {
        source_name: source_name.to_owned(),
        is_word_by_word: lines.iter().any(|l| !l.syllables.is_empty()),
        offset_ms: 0,
        lines,
    }
}

/// Parses NetEase `/api/song/lyric/v1` components, preferring word-by-word YRC and falling back to LRC.
pub fn parse_netease_lyrics(
    yrc: Option<&str>,
    lrc: Option<&str>,
    translation_lrc: Option<&str>,
    romanization_lrc: Option<&str>,
) -> Option<LyricsDocument> {
    if let Some(yrc_raw) = yrc.map(str::trim).filter(|s| !s.is_empty()) {
        let doc = parse_yrc_with_romaji(yrc_raw, translation_lrc, romanization_lrc, "netease-yrc");
        if !doc.lines.is_empty() {
            return Some(doc);
        }
    }
    if let Some(lrc_raw) = lrc.map(str::trim).filter(|s| !s.is_empty()) {
        let doc = parse_lrc_with_romaji(lrc_raw, translation_lrc, romanization_lrc, "netease-lrc");
        if !doc.lines.is_empty() {
            return Some(doc);
        }
    }
    None
}

/// Finds the currently active lyric line index for a given playback position.
pub fn active_line_index(doc: &LyricsDocument, position_ms: u64) -> Option<usize> {
    let adjusted = position_ms.saturating_add_signed(doc.offset_ms);
    doc.lines.iter().rposition(|line| adjusted >= line.start_ms)
}

/// Returns `true` when playback is currently in an instrumental gap >= 4 seconds between lines.
pub fn is_in_interlude(doc: &LyricsDocument, position_ms: u64) -> bool {
    let adjusted = position_ms.saturating_add_signed(doc.offset_ms);
    let Some(idx) = active_line_index(doc, position_ms) else {
        return doc
            .lines
            .first()
            .is_some_and(|first| first.start_ms.saturating_sub(adjusted) >= 4_000);
    };
    let current = &doc.lines[idx];
    if let Some(next) = doc.lines.get(idx + 1) {
        let gap = next.start_ms.saturating_sub(current.end_ms);
        return gap >= 4_000 && adjusted > current.end_ms && adjusted < next.start_ms;
    }
    false
}

pub(crate) fn merge_lrc_translations(lines: &mut [LyricLine], translation_lrc: &str) {
    let trans_lines = parse_lrc_raw(translation_lrc);
    for line in lines {
        if let Some(matched) = trans_lines
            .iter()
            .find(|t| t.start_ms.abs_diff(line.start_ms) <= 300)
        {
            line.translation = Some(matched.text.clone());
        }
    }
}

pub(crate) fn merge_lrc_romanizations(lines: &mut [LyricLine], romanization_lrc: &str) {
    let romaji_lines = parse_lrc_raw(romanization_lrc);
    for line in lines {
        if let Some(matched) = romaji_lines
            .iter()
            .find(|r| r.start_ms.abs_diff(line.start_ms) <= 300)
        {
            line.romanization = Some(matched.text.clone());
        }
    }
}

fn parse_lrc_raw(input: &str) -> Vec<LyricLine> {
    let mut parsed = Vec::new();
    for raw in input.lines() {
        let mut rest = raw.trim();
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            let Some(close) = rest.find(']') else {
                break;
            };
            if let Some(ms) = parse_lrc_timestamp(&rest[1..close]) {
                timestamps.push(ms);
                rest = &rest[close + 1..];
            } else {
                break;
            }
        }
        let text = rest.trim();
        if timestamps.is_empty() || text.is_empty() {
            continue;
        }
        for start_ms in timestamps {
            parsed.push(LyricLine {
                start_ms,
                end_ms: start_ms.saturating_add(4_000),
                text: text.to_owned(),
                syllables: Vec::new(),
                translation: None,
                romanization: None,
                voice: LyricVoice::Main,
            });
        }
    }

    parsed.sort_by_key(|line| line.start_ms);
    for i in 0..parsed.len().saturating_sub(1) {
        let next_start = parsed[i + 1].start_ms;
        if next_start > parsed[i].start_ms {
            parsed[i].end_ms = next_start;
        }
    }
    parsed
}

fn parse_lrc_timestamp(token: &str) -> Option<u64> {
    let (min_s, sec_part) = token.split_once(':')?;
    let minutes: u64 = min_s.parse().ok()?;
    let (sec_s, frac_s) = match sec_part.split_once('.') {
        Some((s, f)) => (s, f),
        None => (sec_part, "0"),
    };
    let seconds: u64 = sec_s.parse().ok()?;
    let millis: u64 = match frac_s.len() {
        0 => 0,
        1 => frac_s.parse::<u64>().ok()? * 100,
        2 => frac_s.parse::<u64>().ok()? * 10,
        _ => frac_s[..3].parse::<u64>().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1_000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_with_translation_alignment() {
        let orig = "[00:10.50]青い雫 瞳に舞う雪\n[00:15.00]遥かティルナノーグ\n";
        let trans = "[00:10.52]蓝色的水滴 瞳孔中雪花飞舞\n[00:15.05]遥远的梦幻岛\n";
        let doc = parse_lrc(orig, Some(trans), "local-sidecar");
        assert_eq!(doc.lines.len(), 2);
        assert_eq!(doc.lines[0].start_ms, 10_500);
        assert_eq!(doc.lines[0].end_ms, 15_000);
        assert_eq!(
            doc.lines[0].translation.as_deref(),
            Some("蓝色的水滴 瞳孔中雪花飞舞")
        );
        assert_eq!(active_line_index(&doc, 12_000), Some(0));
        assert_eq!(active_line_index(&doc, 15_500), Some(1));
    }

    #[test]
    fn parses_yrc_word_by_word_syllables_and_detects_interludes() {
        let yrc = "[12000,3200](12000,800,0)遥か(12800,1200,0)ティル(14000,1200,0)ナノーグ\n\
                   [24000,3000](24000,1500,0)青い(25500,1500,0)雫\n";
        let doc = parse_auto(yrc, None, "netease-yrc");
        assert!(doc.is_word_by_word);
        assert_eq!(doc.lines.len(), 2);
        assert_eq!(doc.lines[0].syllables.len(), 3);
        assert!(is_in_interlude(&doc, 19_000));
        assert!(!is_in_interlude(&doc, 13_000));
    }

    #[test]
    fn parses_netease_v1_payload_skipping_json_credits_with_romaji_and_fallback() {
        let yrc = "{\"t\":0,\"c\":[{\"tx\":\"作词: 唐恬\"}]}\n\
                   [12000,3200](12000,1600,0)爱你(13600,1600,0)孤身\n";
        let trans = "[00:12.02]Love you walking alone\n";
        let roma = "[00:12.01]ai ni gu shen\n";
        let doc = parse_netease_lyrics(Some(yrc), None, Some(trans), Some(roma)).expect("doc");
        assert!(doc.is_word_by_word);
        assert_eq!(doc.lines.len(), 1);
        assert_eq!(doc.lines[0].text, "爱你孤身");
        assert_eq!(
            doc.lines[0].translation.as_deref(),
            Some("Love you walking alone")
        );
        assert_eq!(doc.lines[0].romanization.as_deref(), Some("ai ni gu shen"));

        // Falls back cleanly to standard LRC when YRC is absent.
        let fallback = parse_netease_lyrics(
            Some(""),
            Some("{\"t\":0,\"c\":[]}\n[00:10.00]故事的小黄花\n"),
            None,
            None,
        )
        .expect("lrc fallback");
        assert!(!fallback.is_word_by_word);
        assert_eq!(fallback.lines[0].text, "故事的小黄花");
    }
}
