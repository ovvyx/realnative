//! What a code's text holds, by the formats phones and generators write: links, `WIFI:`, `mailto:` /
//! `MATMSG:`, `tel:`, `sms:` / `SMSTO:`, `geo:`, vCard and `MECARD:`. Anything else is text.

/// The meaning of a code's text.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// An `http(s)` link.
    Url(String),
    /// A Wi-Fi network to join.
    Wifi { ssid: String, password: String, security: WifiSecurity, hidden: bool },
    Email { to: String, subject: String, body: String },
    Phone(String),
    Sms { number: String, body: String },
    /// Coordinates in degrees.
    Geo { lat: f64, lon: f64 },
    /// A contact card: the fields found.
    Contact { name: String, phones: Vec<String>, emails: Vec<String>, organization: String },
    Text(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiSecurity {
    Open,
    Wep,
    /// WPA, WPA2 or WPA3 (personal).
    Wpa,
}

/// Reads what `text` holds.
pub fn content(text: &str) -> Content {
    let t = text.trim();
    let upper = t.to_ascii_uppercase();
    if upper.starts_with("HTTP://") || upper.starts_with("HTTPS://") {
        return Content::Url(t.to_string());
    }
    let bookmark = strip(t, "URLTO:")
        .map(str::to_string)
        .or_else(|| strip(t, "MEBKM:").and_then(|r| fields(r).remove("URL")));
    if let Some(url) = bookmark.map(|u| u.trim().to_string())
        && url.to_ascii_uppercase().starts_with("HTTP")
    {
        return Content::Url(url);
    }
    if let Some(rest) = strip(t, "WIFI:") {
        let f = fields(rest);
        let security = match f.get("T").map(|s| s.to_ascii_uppercase()) {
            Some(s) if s.starts_with("WPA") || s == "SAE" => WifiSecurity::Wpa,
            Some(s) if s == "WEP" => WifiSecurity::Wep,
            _ => WifiSecurity::Open,
        };
        return Content::Wifi {
            ssid: f.get("S").cloned().unwrap_or_default(),
            password: f.get("P").cloned().unwrap_or_default(),
            security,
            hidden: f.get("H").is_some_and(|h| h.eq_ignore_ascii_case("true")),
        };
    }
    if let Some(rest) = strip(t, "MAILTO:") {
        let (to, query) = rest.split_once('?').unwrap_or((rest, ""));
        let q = query_params(query);
        return Content::Email {
            to: decode(to),
            subject: q.iter().find(|(k, _)| k.eq_ignore_ascii_case("subject")).map(|(_, v)| v.clone()).unwrap_or_default(),
            body: q.iter().find(|(k, _)| k.eq_ignore_ascii_case("body")).map(|(_, v)| v.clone()).unwrap_or_default(),
        };
    }
    if let Some(rest) = strip(t, "MATMSG:") {
        let f = fields(rest);
        return Content::Email {
            to: f.get("TO").cloned().unwrap_or_default(),
            subject: f.get("SUB").cloned().unwrap_or_default(),
            body: f.get("BODY").cloned().unwrap_or_default(),
        };
    }
    if let Some(rest) = strip(t, "TEL:") {
        return Content::Phone(rest.trim().to_string());
    }
    if let Some(rest) = strip(t, "SMSTO:") {
        let (number, body) = rest.split_once(':').unwrap_or((rest, ""));
        return Content::Sms { number: number.trim().to_string(), body: body.to_string() };
    }
    if let Some(rest) = strip(t, "SMS:") {
        let (number, query) = rest.split_once('?').unwrap_or((rest, ""));
        let body = query_params(query).into_iter().find(|(k, _)| k.eq_ignore_ascii_case("body")).map(|(_, v)| v).unwrap_or_default();
        let (number, inline) = number.split_once(':').unwrap_or((number, ""));
        return Content::Sms { number: number.trim().to_string(), body: if body.is_empty() { inline.to_string() } else { body } };
    }
    if let Some(rest) = strip(t, "GEO:") {
        let coords = rest.split(['?', ';']).next().unwrap_or_default();
        let mut parts = coords.split(',').map(|p| p.trim().parse::<f64>());
        if let (Some(Ok(lat)), Some(Ok(lon))) = (parts.next(), parts.next())
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon)
        {
            return Content::Geo { lat, lon };
        }
    }
    if upper.starts_with("BEGIN:VCARD") {
        return vcard(t);
    }
    if let Some(rest) = strip(t, "MECARD:") {
        let mut name = String::new();
        let (mut phones, mut emails, mut organization) = (vec![], vec![], String::new());
        for (k, v) in field_list(rest) {
            match k.as_str() {
                // "Last,First".
                "N" => name = v.split(',').rev().map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "),
                "TEL" => phones.push(v),
                "EMAIL" => emails.push(v),
                "ORG" => organization = v,
                _ => {}
            }
        }
        return Content::Contact { name, phones, emails, organization };
    }
    Content::Text(text.to_string())
}

/// `rest` after a case-insensitive `prefix`.
fn strip<'a>(t: &'a str, prefix: &str) -> Option<&'a str> {
    (t.len() >= prefix.len() && t[..prefix.len()].eq_ignore_ascii_case(prefix)).then(|| &t[prefix.len()..])
}

/// `K:value;K2:value;;` (the `WIFI:` / `MECARD:` / `MATMSG:` style), `\` escaping `;,:\"`; the first
/// value of each key.
fn fields(s: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for (k, v) in field_list(s) {
        map.entry(k).or_insert(v);
    }
    map
}

fn field_list(s: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut field = String::new();
    let mut chars = s.chars();
    let mut push = |field: &mut String| {
        if let Some((k, v)) = field.split_once(':') {
            out.push((k.trim().to_ascii_uppercase(), unescape(v)));
        }
        field.clear();
    };
    while let Some(c) = chars.next() {
        match c {
            // Kept escaped until the field is split at its first `:`.
            '\\' => {
                field.push('\\');
                if let Some(n) = chars.next() {
                    field.push(n);
                }
            }
            ';' => push(&mut field),
            _ => field.push(c),
        }
    }
    push(&mut field);
    out
}

fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else {
            out.push(c);
        }
    }
    // `"ssid"`: quotes around a value that could be read as hex.
    if out.len() >= 2 && out.starts_with('"') && out.ends_with('"') {
        out = out[1..out.len() - 1].to_string();
    }
    out
}

fn query_params(q: &str) -> Vec<(String, String)> {
    q.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (decode(k), decode(v))).collect()
}

/// Percent-decoding (`+` stays: mail and SMS bodies use `%20`).
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A vCard (2.1 to 4.0): `FN` (else `N`), `TEL`, `EMAIL`, `ORG`; folded lines joined.
fn vcard(t: &str) -> Content {
    let unfolded = t.replace("\r\n ", "").replace("\n ", "").replace("\r\n\t", "").replace("\n\t", "");
    let (mut full, mut structured) = (String::new(), String::new());
    let (mut phones, mut emails, mut organization) = (vec![], vec![], String::new());
    for line in unfolded.lines() {
        let Some((key, value)) = line.split_once(':') else { continue };
        // `TEL;TYPE=CELL` → `TEL`; `item1.EMAIL` → `EMAIL`.
        let name = key.split(';').next().unwrap_or_default().rsplit('.').next().unwrap_or_default().to_ascii_uppercase();
        let value = value.trim().replace("\\,", ",").replace("\\;", ";").replace("\\n", " ");
        match name.as_str() {
            "FN" => full = value,
            // "Last;First;Middle;Prefix;Suffix".
            "N" => {
                let p: Vec<&str> = value.split(';').collect();
                structured = [p.get(3), p.get(1), p.get(2), p.first(), p.get(4)]
                    .into_iter()
                    .flatten()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            "TEL" => phones.push(value.trim_start_matches("tel:").to_string()),
            "EMAIL" => emails.push(value),
            "ORG" => organization = value.split(';').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
            _ => {}
        }
    }
    Content::Contact { name: if full.is_empty() { structured } else { full }, phones, emails, organization }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(content(" https://example.com/a?b=1 "), Content::Url("https://example.com/a?b=1".into()));
        assert_eq!(content("HTTP://EXAMPLE.COM"), Content::Url("HTTP://EXAMPLE.COM".into()));
        assert_eq!(content("URLTO:https://example.com"), Content::Url("https://example.com".into()));
        assert_eq!(content("MEBKM:TITLE:Example;URL:https\\://example.com;;"), Content::Url("https://example.com".into()));
        assert_eq!(content("example.com"), Content::Text("example.com".into()));
    }

    #[test]
    fn wifi_with_escapes_quotes_and_hidden() {
        assert_eq!(
            content(r#"WIFI:T:WPA;S:My\;Net;P:pa\:ss\\w;H:true;;"#),
            Content::Wifi { ssid: "My;Net".into(), password: "pa:ss\\w".into(), security: WifiSecurity::Wpa, hidden: true }
        );
        assert_eq!(
            content(r#"WIFI:S:"Cafe";T:nopass;;"#),
            Content::Wifi { ssid: "Cafe".into(), password: String::new(), security: WifiSecurity::Open, hidden: false }
        );
        assert!(matches!(content("wifi:T:WEP;S:x;P:y;;"), Content::Wifi { security: WifiSecurity::Wep, .. }));
        assert!(matches!(content("WIFI:T:SAE;S:x;P:y;;"), Content::Wifi { security: WifiSecurity::Wpa, .. }));
    }

    #[test]
    fn mail_phone_sms_geo() {
        assert_eq!(
            content("mailto:a@b.de?subject=Hi%20there&body=Text"),
            Content::Email { to: "a@b.de".into(), subject: "Hi there".into(), body: "Text".into() }
        );
        assert_eq!(
            content("MATMSG:TO:a@b.de;SUB:Hi;BODY:Text;;"),
            Content::Email { to: "a@b.de".into(), subject: "Hi".into(), body: "Text".into() }
        );
        assert_eq!(content("tel:+49 30 123"), Content::Phone("+49 30 123".into()));
        assert_eq!(content("SMSTO:+4930123:Hello: you"), Content::Sms { number: "+4930123".into(), body: "Hello: you".into() });
        assert_eq!(content("sms:+4930123?body=Hi%21"), Content::Sms { number: "+4930123".into(), body: "Hi!".into() });
        assert_eq!(content("geo:52.52,13.405?z=12"), Content::Geo { lat: 52.52, lon: 13.405 });
        assert_eq!(content("geo:200,1"), Content::Text("geo:200,1".into()));
    }

    #[test]
    fn contacts() {
        let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Muster;Erika;;Dr.;\r\nTEL;TYPE=CELL:+49 170 1\r\nitem1.EMAIL;TYPE=INTERNET:erika@\r\n example.com\r\nORG:Firma GmbH;Team\r\nEND:VCARD";
        assert_eq!(
            content(card),
            Content::Contact {
                name: "Dr. Erika Muster".into(),
                phones: vec!["+49 170 1".into()],
                emails: vec!["erika@example.com".into()],
                organization: "Firma GmbH, Team".into(),
            }
        );
        assert_eq!(
            content("MECARD:N:Muster,Erika;TEL:+49 170 1;EMAIL:e@x.de;;"),
            Content::Contact { name: "Erika Muster".into(), phones: vec!["+49 170 1".into()], emails: vec!["e@x.de".into()], organization: String::new() }
        );
    }

    #[test]
    fn anything_else_is_text() {
        assert_eq!(content("4006381333931"), Content::Text("4006381333931".into()));
        assert_eq!(content("Hallo"), Content::Text("Hallo".into()));
    }
}
