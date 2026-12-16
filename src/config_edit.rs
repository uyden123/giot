//! Saves edited settings into `config.toml` without losing the user's comments: each value is replaced in place on its own line (docs/arch/architecture.md § Panel, tab "Cài đặt").
//! Pure text in, text out; the shell reads the file, calls `apply`, writes the result atomically and then reloads the config. Unknown lines, comments and key order are never touched.

use crate::settings::{FieldKind, SettingValue, FIELDS};

/// The file split into lines (without terminators) so edits are line-local; `join` restores the original line ending style.
struct Doc {
    lines: Vec<String>,
    eol: &'static str,
    final_eol: bool,
}

impl Doc {
    fn parse(text: &str) -> Doc {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let final_eol = text.ends_with('\n');
        let body = text.strip_suffix('\n').unwrap_or(text);
        let lines = if text.is_empty() { Vec::new() } else { body.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect() };
        Doc { lines, eol, final_eol }
    }

    fn join(&self) -> String {
        let mut out = self.lines.join(self.eol);
        if self.final_eol || self.lines.is_empty() {
            out.push_str(self.eol);
        }
        out
    }

    /// `(header line, end)` of `[section]`: the lines after the header up to the next table header.
    fn section(&self, name: &str) -> Option<(usize, usize)> {
        let header = self.lines.iter().position(|l| header_name(l) == Some(name))?;
        let end = self.lines[header + 1..].iter().position(|l| header_name(l).is_some() || l.trim_start().starts_with("[[")).map_or(self.lines.len(), |i| header + 1 + i);
        Some((header, end))
    }
}

/// `[name]` (optionally followed by a comment) -> `name`.
fn header_name(line: &str) -> Option<&str> {
    let t = line.trim();
    let inner = t.strip_prefix('[').filter(|r| !r.starts_with('['))?;
    let close = inner.find(']')?;
    let rest = inner[close + 1..].trim();
    (rest.is_empty() || rest.starts_with('#')).then(|| inner[..close].trim())
}

/// Byte range of the value in `key = value  # comment`, when `line` assigns `key`.
fn value_span(line: &str, key: &str) -> Option<(usize, usize)> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let after_key = rest.strip_prefix(key)?;
    let eq = after_key.trim_start().strip_prefix('=')?;
    let value_start = line.len() - eq.len() + (eq.len() - eq.trim_start().len());
    let value = &line[value_start..];
    let len = if value.starts_with('"') {
        let mut escaped = false;
        let close = value.char_indices().skip(1).find(|&(_, c)| {
            let hit = c == '"' && !escaped;
            escaped = c == '\\' && !escaped;
            hit
        });
        close.map_or(value.len(), |(i, _)| i + 1)
    } else {
        value.find('#').unwrap_or(value.len())
    };
    let trimmed = value[..len].trim_end().len();
    Some((value_start, value_start + trimmed))
}

/// Replaces the value of `key` inside `[section]` of `text` with `value`, keeping the line's indentation and any trailing `# comment`.
/// A missing key is appended at the end of its section (after a blank-free run of its other keys), a missing section is appended at the end of the file with its header. `Err` for a value that cannot be written (non-finite float, a `"` or newline in text).
pub fn set_value(text: &str, section: &str, key: &str, value: &SettingValue) -> Result<String, String> {
    let options = FIELDS.iter().find(|f| f.section == section && f.key == key).map_or(&[][..], |f| match f.kind {
        FieldKind::Choice { options } => options,
        _ => &[],
    });
    let lit = literal(value, options)?;
    let mut doc = Doc::parse(text);
    match doc.section(section) {
        Some((header, end)) => {
            let found = (header + 1..end).find_map(|i| value_span(&doc.lines[i], key).map(|span| (i, span)));
            if let Some((i, (from, to))) = found {
                doc.lines[i].replace_range(from..to, &lit);
            } else {
                let last_assignment = (header + 1..end).rev().find(|&i| is_assignment(&doc.lines[i])).unwrap_or(header);
                doc.lines.insert(last_assignment + 1, format!("{key} = {lit}"));
            }
        }
        None => {
            if doc.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                doc.lines.push(String::new());
            }
            doc.lines.push(format!("[{section}]"));
            doc.lines.push(format!("{key} = {lit}"));
            doc.final_eol = true;
        }
    }
    Ok(doc.join())
}

fn is_assignment(line: &str) -> bool {
    let t = line.trim_start();
    !t.starts_with('#') && t.contains('=')
}

/// Applies several edits (`settings::FIELDS` index, value) in order and returns the new text; stops at the first error and returns it, leaving nothing half-applied.
pub fn apply(text: &str, edits: &[(usize, SettingValue)]) -> Result<String, String> {
    let mut out = text.to_string();
    for (index, value) in edits {
        let field = FIELDS.get(*index).ok_or_else(|| format!("Không có mục cài đặt số {index}."))?;
        if !kind_accepts(field.kind, value) {
            return Err(format!("Giá trị của \"{}\" không đúng loại.", field.label_vi));
        }
        out = set_value(&out, field.section, field.key, value)?;
    }
    Ok(out)
}

fn kind_accepts(kind: FieldKind, value: &SettingValue) -> bool {
    matches!(
        (kind, value),
        (FieldKind::Toggle, SettingValue::Bool(_))
            | (FieldKind::Int { .. }, SettingValue::Int(_))
            | (FieldKind::Float { .. }, SettingValue::Float(_))
            | (FieldKind::Time, SettingValue::Time(_))
            | (FieldKind::Text { .. }, SettingValue::Text(_))
            | (FieldKind::Choice { .. }, SettingValue::Choice(_))
    )
}

/// The TOML literal of a value (`true`, `45`, `1.6`, `"08:00"`, `"near_clock"`); times are quoted `HH:MM`.
pub fn literal(value: &SettingValue, choice_options: &[&str]) -> Result<String, String> {
    match value {
        SettingValue::Bool(b) => Ok(b.to_string()),
        SettingValue::Int(i) => Ok(i.to_string()),
        SettingValue::Float(f) if f.is_finite() => Ok(format!("{f:?}")),
        SettingValue::Float(_) => Err("Số thực không hợp lệ.".to_string()),
        SettingValue::Time(m) if *m < 1440 => Ok(format!("\"{:02}:{:02}\"", m / 60, m % 60)),
        SettingValue::Time(_) => Err("Giờ phải nằm trong 00:00 đến 23:59.".to_string()),
        SettingValue::Text(s) if s.chars().any(|c| c == '"' || c == '\\' || c.is_control()) => Err("Chữ không được có dấu nháy kép, dấu gạch ngược hay xuống dòng.".to_string()),
        SettingValue::Text(s) => Ok(format!("\"{s}\"")),
        SettingValue::Choice(i) => choice_options.get(*i).map(|o| format!("\"{o}\"")).ok_or_else(|| "Lựa chọn không có trong danh sách.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, DEFAULT_TEMPLATE};
    use crate::settings::{clamp, read};

    /// A value different from the default that stays valid next to the other edited fields.
    fn changed(index: usize) -> SettingValue {
        let f = &FIELDS[index];
        let cur = read(&Config::default(), f).expect("scalar field");
        match (f.kind, cur) {
            (FieldKind::Toggle, SettingValue::Bool(b)) => SettingValue::Bool(!b),
            (FieldKind::Int { min, max, .. }, SettingValue::Int(i)) => SettingValue::Int(if i == max { min } else { max }),
            (FieldKind::Float { min, max, .. }, SettingValue::Float(x)) => SettingValue::Float(if x == max { min } else { max }),
            (FieldKind::Time, SettingValue::Time(m)) => SettingValue::Time(match f.key {
                "start" => m - 30,
                "lunch_start" => m - 15,
                _ => m + 30,
            }),
            (FieldKind::Text { .. }, SettingValue::Text(s)) => SettingValue::Text(format!("{s}x")),
            (FieldKind::Choice { options }, SettingValue::Choice(i)) => SettingValue::Choice((i + 1) % options.len()),
            other => panic!("kind and value disagree: {other:?}"),
        }
    }

    fn scalar_indices() -> Vec<usize> {
        (0..FIELDS.len()).filter(|&i| FIELDS[i].kind != FieldKind::List).collect()
    }

    #[test]
    fn every_field_kind_round_trips_through_the_real_template() {
        let edits: Vec<(usize, SettingValue)> = scalar_indices().into_iter().map(|i| (i, changed(i))).collect();
        let kinds: std::collections::HashSet<_> = edits.iter().map(|(i, _)| std::mem::discriminant(&FIELDS[*i].kind)).collect();
        assert_eq!(kinds.len(), 6, "toggle, int, float, time, text and choice are all exercised");
        let text = apply(DEFAULT_TEMPLATE, &edits).expect("edits apply");
        let cfg = Config::parse(&text).expect("edited file parses");
        for (i, v) in &edits {
            assert_eq!(read(&cfg, &FIELDS[*i]), clamp(&FIELDS[*i], v.clone()), "{}.{}", FIELDS[*i].section, FIELDS[*i].key);
        }
        let untouched = Config::default();
        assert_eq!((cfg.schedule.work_days, cfg.lines.custom, cfg.lan.peers), (untouched.schedule.work_days, untouched.lines.custom, untouched.lan.peers));
    }

    #[test]
    fn comments_order_and_trailing_comments_survive() {
        let edits: Vec<(usize, SettingValue)> = scalar_indices().into_iter().map(|i| (i, changed(i))).collect();
        let text = apply(DEFAULT_TEMPLATE, &edits).expect("edits apply");
        let comments = |t: &str| t.lines().filter_map(|l| l.find('#').map(|i| l[i..].to_string())).collect::<Vec<_>>();
        assert_eq!(comments(&text), comments(DEFAULT_TEMPLATE));
        let headers = |t: &str| t.lines().filter(|l| l.starts_with('[')).map(str::to_string).collect::<Vec<_>>();
        assert_eq!(headers(&text), headers(DEFAULT_TEMPLATE));
        assert_eq!(text.lines().count(), DEFAULT_TEMPLATE.lines().count());
        assert!(text.contains("app_reactions = true  # bật thì Giọt bình luận"), "spacing before a trailing comment is kept");
        assert!(text.contains("entrances = \"all\"  # hoặc danh sách id"), "an untouched list line is verbatim");
    }

    #[test]
    fn a_missing_key_joins_its_section_and_a_missing_section_goes_last() {
        let src = "# top\n[schedule]\nstart = \"08:00\"  # when\n\n# the end\n[ui]\nhandle = true\n";
        let with_key = set_value(src, "schedule", "end", &SettingValue::Time(17 * 60)).expect("key");
        assert_eq!(with_key, "# top\n[schedule]\nstart = \"08:00\"  # when\nend = \"17:00\"\n\n# the end\n[ui]\nhandle = true\n");
        let with_section = set_value(src, "garden", "scale", &SettingValue::Float(1.5)).expect("section");
        assert!(with_section.ends_with("handle = true\n\n[garden]\nscale = 1.5\n"), "{with_section}");
        let from_empty = set_value("", "ui", "handle", &SettingValue::Bool(false)).expect("empty file");
        assert_eq!(from_empty, "[ui]\nhandle = false\n");
        let no_final_newline = set_value("[ui]\nhandle = true", "ui", "handle", &SettingValue::Bool(false)).expect("no final newline");
        assert_eq!(no_final_newline, "[ui]\nhandle = false");
    }

    #[test]
    fn crlf_files_stay_crlf_and_indentation_is_kept() {
        let src = "[behavior]\r\n  sound = false # quiet\r\n";
        let out = set_value(src, "behavior", "sound", &SettingValue::Bool(true)).expect("crlf");
        assert_eq!(out, "[behavior]\r\n  sound = true # quiet\r\n");
        let added = set_value(src, "behavior", "fps", &SettingValue::Int(75)).expect("crlf add");
        assert_eq!(added, "[behavior]\r\n  sound = false # quiet\r\nfps = 75\r\n");
    }

    #[test]
    fn a_key_in_another_section_or_a_comment_is_not_edited() {
        let src = "[a]\nsound = 1\n# sound = 2\n[b]\nsound = 3\n";
        let out = set_value(src, "b", "sound", &SettingValue::Int(9)).expect("section b");
        assert_eq!(out, "[a]\nsound = 1\n# sound = 2\n[b]\nsound = 9\n");
    }

    #[test]
    fn a_string_value_with_a_hash_and_escaped_quotes_is_replaced_whole() {
        let src = "[character]\nuser_title = \"a # b \\\" c\"  # note\n";
        let out = set_value(src, "character", "user_title", &SettingValue::Text("Sếp".into())).expect("string");
        assert_eq!(out, "[character]\nuser_title = \"Sếp\"  # note\n");
    }

    #[test]
    fn bad_values_error_and_edit_nothing() {
        let bad = [
            SettingValue::Float(f32::NAN),
            SettingValue::Float(f32::INFINITY),
            SettingValue::Text("a\"b".into()),
            SettingValue::Text("a\nb".into()),
            SettingValue::Text("a\\b".into()),
            SettingValue::Time(1440),
            SettingValue::Choice(5),
        ];
        for v in bad {
            assert!(set_value(DEFAULT_TEMPLATE, "garden", "corner", &v).is_err(), "{v:?}");
        }
        let corner = FIELDS.iter().position(|f| f.key == "corner").expect("corner");
        let sound = FIELDS.iter().position(|f| f.key == "sound").expect("sound");
        assert!(apply(DEFAULT_TEMPLATE, &[(sound, SettingValue::Bool(true)), (corner, SettingValue::Choice(5))]).is_err());
        assert!(apply(DEFAULT_TEMPLATE, &[(sound, SettingValue::Int(1))]).is_err(), "wrong kind");
        let list = FIELDS.iter().position(|f| f.kind == FieldKind::List).expect("a list");
        assert!(apply(DEFAULT_TEMPLATE, &[(list, SettingValue::Bool(true))]).is_err(), "lists are not editable here");
        assert!(apply(DEFAULT_TEMPLATE, &[(FIELDS.len(), SettingValue::Bool(true))]).is_err());
    }

    #[test]
    fn literals_are_toml() {
        assert_eq!(literal(&SettingValue::Bool(true), &[]).as_deref(), Ok("true"));
        assert_eq!(literal(&SettingValue::Int(45), &[]).as_deref(), Ok("45"));
        assert_eq!(literal(&SettingValue::Float(1.6), &[]).as_deref(), Ok("1.6"));
        assert_eq!(literal(&SettingValue::Float(2.0), &[]).as_deref(), Ok("2.0"));
        assert_eq!(literal(&SettingValue::Time(8 * 60), &[]).as_deref(), Ok("\"08:00\""));
        assert_eq!(literal(&SettingValue::Choice(1), &["near_clock", "far_from_clock"]).as_deref(), Ok("\"far_from_clock\""));
    }
}
