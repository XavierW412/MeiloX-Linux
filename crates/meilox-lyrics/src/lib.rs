//! Independent multi-source lyric parsing and word-by-word timeline resolution.
//!
//! Supports standard LRC, NetEase YRC word-level timestamps, and AMLL TTML lines.

use meilox_model::{LyricLine, LyricSyllable, LyricVoice, LyricsDocument};

/// Parses standard LRC lyrics (including optional translation LRC alignment).
pub fn parse_lrc(lrc: &str, translation_lrc: Option<&str>, source_name: &str) -> LyricsDocument {
    let mut lines = parse_lrc_raw(lrc);
    if let Some(trans_raw) = translation_lrc {
        let trans_lines = parse_lrc_raw(trans_raw);
        for line in &mut lines {
            if let Some(matched) = trans_lines
                .iter()
                .find(|t| t.start_ms.abs_diff(line.start_ms) <= 250)
            {
                line.translation = Some(matched.text.clone());
            }
        }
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
        let trans_lines = parse_lrc_raw(trans_raw);
        for line in &mut lines {
            if let Some(matched) = trans_lines
                .iter()
                .find(|t| t.start_ms.abs_diff(line.start_ms) <= 300)
            {
                line.translation = Some(matched.text.clone());
            }
        }
    }

    LyricsDocument {
        source_name: source_name.to_owned(),
        is_word_by_word: lines.iter().any(|l| !l.syllables.is_empty()),
        offset_ms: 0,
        lines,
    }
}

/// Finds the currently active lyric line index for a given playback position.
pub fn active_line_index(doc: &LyricsDocument, position_ms: u64) -> Option<usize> {
    let adjusted = position_ms.saturating_add_signed(doc.offset_ms);
    doc.lines.iter().rposition(|line| adjusted >= line.start_ms)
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
    fn parses_yrc_word_by_word_syllables() {
        let yrc = "[12000,3200](12000,800,0)遥か(12800,1200,0)ティル(14000,1200,0)ナノーグ\n";
        let doc = parse_yrc(yrc, None, "netease-yrc");
        assert!(doc.is_word_by_word);
        assert_eq!(doc.lines.len(), 1);
        assert_eq!(doc.lines[0].text, "遥かティルナノーグ");
        assert_eq!(doc.lines[0].syllables.len(), 3);
        assert_eq!(doc.lines[0].syllables[1].start_ms, 12_800);
        assert_eq!(doc.lines[0].syllables[1].text, "ティル");
    }
}
