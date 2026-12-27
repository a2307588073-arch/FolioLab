fn json_string_after(input: &str, start: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    let mut i = start;
    while i < bytes.len() && bytes[i] != b'"' {
        i += 1;
    }
    if i == bytes.len() {
        return None;
    }
    i += 1;
    let mut value = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((value, i + 1)),
            b'\\' if i + 1 < bytes.len() => {
                i += 1;
                value.push(match bytes[i] {
                    b'n' => '\n',
                    b'r' => '\r',
                    b't' => '\t',
                    other => other as char,
                });
            }
            byte if byte < 0x80 => value.push(byte as char),
            _ => {
                let tail = std::str::from_utf8(&bytes[i..]).ok()?;
                let character = tail.chars().next()?;
                value.push(character);
                i += character.len_utf8() - 1;
            }
        }
        i += 1;
    }
    None
}

fn json_string_array_value(input: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\"");
    let key_pos = input.find(&marker)? + marker.len();
    let colon = input[key_pos..].find(':')? + key_pos + 1;
    let array = input[colon..].find('[')? + colon + 1;
    json_string_after(input, array).map(|pair| pair.0)
}

fn json_object_string(input: &str, key: &str) -> Option<String> {
    json_object_string_from(input, key, 0).map(|pair| pair.0)
}

fn json_object_string_from(input: &str, key: &str, start: usize) -> Option<(String, usize)> {
    let marker = format!("\"{key}\"");
    let key_pos = input[start..].find(&marker)? + start + marker.len();
    let colon = input[key_pos..].find(':')? + key_pos + 1;
    let pair = json_string_after(input, colon)?;
    (!pair.0.is_empty()).then_some(pair)
}

fn json_year(input: &str) -> Option<String> {
    let issued = input.find("\"issued\"")?;
    let parts = input[issued..].find("date-parts")? + issued;
    let start = input[parts..].find('[')? + parts + 1;
    let digits = input[start..].trim_start_matches(|ch: char| !ch.is_ascii_digit());
    let year: String = digits.chars().take_while(char::is_ascii_digit).collect();
    (!year.is_empty()).then_some(year)
}

fn json_authors(input: &str) -> Option<String> {
    let authors_at = input.find("\"author\"")?;
    let mut cursor = authors_at;
    let mut authors = Vec::new();
    while let Some(offset) = input[cursor..].find("\"family\"") {
        cursor += offset;
        if let Some((family, next)) = json_object_string_from(input, "family", cursor) {
            let author_start = input[..cursor].rfind('{').unwrap_or(cursor);
            let given = json_object_string_from(input, "given", author_start)
                .map(|pair| pair.0)
                .unwrap_or_default();
            authors.push(if given.is_empty() {
                family
            } else {
                format!("{family}, {given}")
            });
            cursor = next;
        } else {
            cursor += "\"family\"".len();
        }
        if authors.len() >= 12 {
            break;
        }
    }
    (!authors.is_empty()).then(|| authors.join("; "))
}

#[test]
fn parses_common_crossref_fields() {
    let response = r#"{"message":{"title":["A paper title"],"container-title":["Research Journal"],"issued":{"date-parts":[[2025,4,1]]},"author":[{"given":"Mei","family":"Zhang"}],"volume":"12","issue":"2","page":"3-9"}}"#;
    assert_eq!(
        json_string_array_value(response, "title").as_deref(),
        Some("A paper title")
    );
    assert_eq!(
        json_string_array_value(response, "container-title").as_deref(),
        Some("Research Journal")
    );
    assert_eq!(json_year(response).as_deref(), Some("2025"));
    assert_eq!(json_authors(response).as_deref(), Some("Zhang, Mei"));
    assert_eq!(
        json_object_string(response, "volume").as_deref(),
        Some("12")
    );
}
