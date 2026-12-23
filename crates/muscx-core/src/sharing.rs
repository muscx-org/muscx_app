/// Build a public catalog link, independent of the private music server.
pub fn last_fm(artist: &str, album: Option<&str>) -> Option<String> {
    if artist.trim().is_empty() {
        return None;
    }
    // Last.fm uses double escaping for routing characters such as the slash in AC/DC.
    fn segment(value: &str) -> String {
        value
            .trim()
            .as_bytes()
            .iter()
            .map(|byte| {
                if b"/+?#%".contains(byte) {
                    format!("%25{byte:02X}")
                } else if byte.is_ascii_alphanumeric() || b"-_.~".contains(byte) {
                    (*byte as char).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect()
    }
    let mut url = format!("https://www.last.fm/music/{}", segment(artist));
    if let Some(album) = album.filter(|album| !album.trim().is_empty()) {
        url.push('/');
        url.push_str(&segment(album));
    }
    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_links_encode_metadata_as_individual_segments() {
        assert_eq!(
            last_fm("AC/DC", Some("A + B?#")).unwrap(),
            "https://www.last.fm/music/AC%252FDC/A%20%252B%20B%253F%2523"
        );
        assert_eq!(
            last_fm("Björk", None).unwrap(),
            "https://www.last.fm/music/Bj%C3%B6rk"
        );
        assert!(last_fm(" ", Some("Album")).is_none());
    }
}
