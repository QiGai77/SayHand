//! Public, bundled provider address templates. The catalog is data only;
//! selecting an entry does not contact a provider or create credentials.
//! Normal offers/probe/Accounts::enter performs all real requests and storage.
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id: String,
    pub zh: String,
    pub en: String,
    pub group: String,
    pub protocol: String,
    pub work: String,
    pub hear: String,
    pub docs: String,
    pub key_page: String,
}

static ALL: LazyLock<Vec<Preset>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../defaults/provider-presets.json"))
        .expect("bundled provider catalog")
});

pub fn all() -> &'static [Preset] { &ALL }

/// WebView may name a bundled identifier, never submit an arbitrary URL to
/// ShellExecute. Documentation and console links are HTTPS allowlisted data.
pub fn page(id: &str, key: bool) -> Option<&'static str> {
    let p = all().iter().find(|p| p.id == id)?;
    Some(if key && !p.key_page.is_empty() { &p.key_page } else { &p.docs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{self, Format};
    use std::collections::HashSet;

    #[test]
    fn provider_presets_are_unique_and_have_real_wire_routes() {
        let mut ids = HashSet::new();
        assert!(all().len() >= 20);
        for p in all() {
            assert!(ids.insert(p.id.as_str()));
            assert!(["official", "gateway", "local"].contains(&p.group.as_str()));
            assert!(!p.zh.is_empty() && !p.en.is_empty());
            let expected = match p.protocol.as_str() {
                "Responses" => Format::Responses,
                "Messages" => Format::Messages,
                "Chat" => Format::Chat,
                _ => panic!("unknown protocol"),
            };
            // Explicit API paths avoid probing unrelated wire formats.
            let found = wire::addresses(&p.work).unwrap_or_else(|_| panic!("bad route: {}", p.id));
            assert_eq!(found, vec![(expected, p.work.clone())], "{}", p.id);
            let u = reqwest::Url::parse(&p.work).unwrap();
            if p.group == "local" {
                assert_eq!(u.host_str(), Some("127.0.0.1"));
                assert_eq!(u.scheme(), "http");
            } else {
                assert_eq!(u.scheme(), "https");
            }
            assert!(u.username().is_empty() && u.password().is_none() && u.query().is_none());
            if !p.hear.is_empty() {
                let speech = reqwest::Url::parse(&p.hear).unwrap();
                assert_eq!(speech.origin(), u.origin(), "speech key must stay at provider");
                assert!(speech.username().is_empty() && speech.password().is_none() && speech.query().is_none());
            }
            for url in [&p.docs, &p.key_page].into_iter().filter(|s| !s.is_empty()) {
                let link = reqwest::Url::parse(url).unwrap();
                assert_eq!(link.scheme(), "https");
                assert!(link.username().is_empty() && link.password().is_none());
            }
        }
        assert_eq!(all().iter().filter(|p| p.group == "local").count(), 5);
        assert!(all().iter().filter(|p| !p.hear.is_empty()).count() >= 5);
    }

    #[test]
    fn provider_presets_links_are_allowlisted() {
        assert_eq!(page("openai", true), Some("https://platform.openai.com/api-keys"));
        assert_eq!(page("ollama", true), page("ollama", false));
        let magpie=all().iter().find(|p|p.id=="magpie").unwrap();
        assert_eq!(magpie.work,"http://127.0.0.1:3425/v1/chat/completions");
        assert!(magpie.hear.is_empty());
        assert_eq!(page("magpie",false),Some("https://github.com/yetone/magpie/blob/main/docs/integrating.md"));
        assert_eq!(page("https://untrusted.example", false), None);
        assert_eq!(page("openai/../../evil", true), None);
    }
}
