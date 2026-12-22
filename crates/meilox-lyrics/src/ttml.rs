//! AMLL-compatible TTML (`http://www.w3.org/ns/ttml`) word-by-word lyric parser.
//!
//! Supports:
//! - `<p begin="..." end="..." ttm:agent="v1|v2">` line timings & duet voice alignment
//! - `<span begin="..." end="...">syllable</span>` word-level karaoke timings
//! - `<span ttm:role="x-translation">` and `<span ttm:role="x-roman">` sub-lines
//! - `<span ttm:role="x-bg">` background/accompaniment vocal lines

use std::collections::BTreeMap;

use meilox_model::{LyricLine, LyricSyllable, LyricVoice, LyricsDocument};
use roxmltree::{Document, Node};

/// Parses an AMLL / Apple Music TTML XML document into a normalized `LyricsDocument`.
pub fn parse_ttml(xml: &str, source_name: &str) -> LyricsDocument {
    let normalized = xml
        .replace(" </span><span", "</span> <span")
        .replace(",</span><span", ",</span> <span");

    let Ok(doc) = Document::parse(&normalized) else {
        return LyricsDocument {
            source_name: source_name.to_owned(),
            is_word_by_word: false,
            offset_ms: 0,
            lines: Vec::new(),
        };
    };

    // Map declared agents: first agent = Main, second+ agent = DuetSecondary
    let mut agent_voices: BTreeMap<String, LyricVoice> = BTreeMap::new();
    let mut agent_order = 0usize;
    for node in doc.descendants().filter(|n| n.tag_name().name() == "agent") {
        if let Some(id) = attr_by_local(node, "id") {
            let voice = if agent_order == 0 {
                LyricVoice::Main
            } else {
                LyricVoice::DuetSecondary
            };
            agent_voices.insert(id.to_owned(), voice);
            agent_order += 1;
        }
    }

    let mut lines = Vec::new();
    for p in doc.descendants().filter(|n| n.tag_name().name() == "p") {
        parse_p_node(p, &agent_voices, &mut lines);
    }

    lines.sort_by_key(|l| l.start_ms);

    LyricsDocument {
        source_name: source_name.to_owned(),
        is_word_by_word: lines.iter().any(|l| !l.syllables.is_empty()),
        offset_ms: 0,
        lines,
    }
}

fn parse_p_node(
    p: Node<'_, '_>,
    agent_voices: &BTreeMap<String, LyricVoice>,
    lines: &mut Vec<LyricLine>,
) {
    let Some(start_ms) = p.attribute("begin").and_then(parse_ttml_time_ms) else {
        return;
    };
    let end_ms = p
        .attribute("end")
        .and_then(parse_ttml_time_ms)
        .unwrap_or_else(|| start_ms.saturating_add(4_000));

    let voice = attr_by_local(p, "agent")
        .and_then(|id| agent_voices.get(id).copied())
        .unwrap_or(LyricVoice::Main);

    let mut syllables = Vec::new();
    let mut full_text = String::new();
    let mut translation = None;
    let mut romanization = None;
    let mut bg_lines = Vec::new();

    for child in p.children() {
        if child.is_text() {
            if let Some(t) = child.text()
                && (!t.trim().is_empty() || (!full_text.is_empty() && t == " "))
            {
                full_text.push_str(t);
            }
            continue;
        }
        if !child.is_element() || child.tag_name().name() != "span" {
            continue;
        }
        match attr_by_local(child, "role") {
            Some("x-translation") => {
                let t = collect_plain_text(child).trim().to_owned();
                if !t.is_empty() {
                    translation = Some(t);
                }
            }
            Some("x-roman") => {
                let r = collect_plain_text(child).trim().to_owned();
                if !r.is_empty() {
                    romanization = Some(r);
                }
            }
            Some("x-bg") => {
                if let Some(bg_line) = parse_bg_span(child, start_ms, end_ms) {
                    bg_lines.push(bg_line);
                }
            }
            _ => {
                let text = collect_plain_text(child);
                if text.is_empty() {
                    continue;
                }
                if let (Some(sb), Some(se)) = (
                    child.attribute("begin").and_then(parse_ttml_time_ms),
                    child.attribute("end").and_then(parse_ttml_time_ms),
                ) {
                    syllables.push(LyricSyllable {
                        start_ms: sb,
                        duration_ms: se.saturating_sub(sb),
                        text: text.clone(),
                    });
                }
                full_text.push_str(&text);
            }
        }
    }

    let trimmed = full_text.trim().to_owned();
    if !trimmed.is_empty() {
        lines.push(LyricLine {
            start_ms,
            end_ms,
            text: trimmed,
            syllables,
            translation,
            romanization,
            voice,
        });
    }
    lines.extend(bg_lines);
}

fn parse_bg_span(span: Node<'_, '_>, fallback_start: u64, fallback_end: u64) -> Option<LyricLine> {
    let start_ms = span
        .attribute("begin")
        .and_then(parse_ttml_time_ms)
        .unwrap_or(fallback_start);
    let end_ms = span
        .attribute("end")
        .and_then(parse_ttml_time_ms)
        .unwrap_or(fallback_end);
    let mut syllables = Vec::new();
    let mut text = String::new();
    for child in span.children() {
        if child.is_element() && child.tag_name().name() == "span" {
            let chunk = collect_plain_text(child);
            if let (Some(sb), Some(se)) = (
                child.attribute("begin").and_then(parse_ttml_time_ms),
                child.attribute("end").and_then(parse_ttml_time_ms),
            ) {
                syllables.push(LyricSyllable {
                    start_ms: sb,
                    duration_ms: se.saturating_sub(sb),
                    text: chunk.clone(),
                });
            }
            text.push_str(&chunk);
        } else if let Some(t) = child.text() {
            text.push_str(t);
        }
    }
    let trimmed = text.trim().to_owned();
    if trimmed.is_empty() {
        return None;
    }
    Some(LyricLine {
        start_ms,
        end_ms,
        text: trimmed,
        syllables,
        translation: None,
        romanization: None,
        voice: LyricVoice::Background,
    })
}

fn attr_by_local<'a>(node: Node<'a, '_>, local_name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == local_name)
        .map(|a| a.value())
}

fn collect_plain_text(node: Node<'_, '_>) -> String {
    let mut buf = String::new();
    for desc in node.descendants() {
        if desc.is_text()
            && let Some(t) = desc.text()
        {
            buf.push_str(t);
        }
    }
    buf
}

/// Parses TTML clock expressions (`HH:MM:SS.mmm`, `MM:SS.mmm`, or `12.345s`).
pub fn parse_ttml_time_ms(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if let Some(secs_str) = trimmed.strip_suffix('s') {
        let secs: f64 = secs_str.parse().ok()?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        return Some((secs * 1_000.0).round().max(0.0) as u64);
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.as_slice() {
        [mm, ss] => {
            let m: u64 = mm.parse().ok()?;
            let s_ms = parse_seconds_ms(ss)?;
            Some(m * 60_000 + s_ms)
        }
        [hh, mm, ss] => {
            let h: u64 = hh.parse().ok()?;
            let m: u64 = mm.parse().ok()?;
            let s_ms = parse_seconds_ms(ss)?;
            Some(h * 3_600_000 + m * 60_000 + s_ms)
        }
        _ => None,
    }
}

fn parse_seconds_ms(token: &str) -> Option<u64> {
    let (whole_part, frac_part) = match token.split_once('.') {
        Some((s, f)) => (s, f),
        None => (token, "0"),
    };
    let seconds: u64 = whole_part.parse().ok()?;
    let millis: u64 = match frac_part.len() {
        0 => 0,
        1 => frac_part.parse::<u64>().ok()? * 100,
        2 => frac_part.parse::<u64>().ok()? * 10,
        _ => frac_part[..3].parse::<u64>().ok()?,
    };
    Some(seconds * 1_000 + millis)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn parses_amll_ttml_fixture_with_syllables_duet_translation_and_bg() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/lyrics/sample-amll.ttml");
        let xml = std::fs::read_to_string(&fixture).expect("read ttml fixture");
        let doc = parse_ttml(&xml, "amll-ttml-db");

        assert!(doc.is_word_by_word);
        assert_eq!(doc.lines.len(), 3);
        assert_eq!(doc.lines[0].voice, LyricVoice::Main);
        assert_eq!(doc.lines[0].syllables.len(), 3);
        assert_eq!(
            doc.lines[0].translation.as_deref(),
            Some("风 发出最原始的响声")
        );
        assert_eq!(
            doc.lines[0].romanization.as_deref(),
            Some("ka ze ge n sho no do yo me ki")
        );

        assert_eq!(doc.lines[1].voice, LyricVoice::DuetSecondary);
        assert_eq!(doc.lines[1].text, "遥かティルナノーグ");

        assert_eq!(doc.lines[2].voice, LyricVoice::Background);
        assert_eq!(doc.lines[2].text, "(ah...)");
    }
}
