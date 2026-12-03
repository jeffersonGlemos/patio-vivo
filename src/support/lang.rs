//! Translations. Phrases live in `lang/<locale>/*.json` as flat `key => text` maps with `:name`
//! placeholders, Laravel style. The server translates what it prints itself (console output);
//! anything stored and shown to visitors, such as a mission's stop labels, is kept as a [`Text`]
//! (a key and its parameters) so each browser renders it in its own language.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use laravel::session::Session;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    #[serde(rename = "pt_BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

/// Every translation file, merged per locale in this order.
const FILES: [(Locale, &str); 8] = [
    (Locale::PtBr, include_str!("../../lang/pt_BR/app.json")),
    (Locale::PtBr, include_str!("../../lang/pt_BR/yard.json")),
    (Locale::PtBr, include_str!("../../lang/pt_BR/orders.json")),
    (Locale::PtBr, include_str!("../../lang/pt_BR/control.json")),
    (Locale::En, include_str!("../../lang/en/app.json")),
    (Locale::En, include_str!("../../lang/en/yard.json")),
    (Locale::En, include_str!("../../lang/en/orders.json")),
    (Locale::En, include_str!("../../lang/en/control.json")),
];

impl Locale {
    pub const ALL: [Locale; 2] = [Locale::PtBr, Locale::En];

    pub fn code(self) -> &'static str {
        match self {
            Locale::PtBr => "pt_BR",
            Locale::En => "en",
        }
    }

    /// Accepts `pt_BR`, `pt-BR`, `pt`, `en`, `en-US` and the like.
    pub fn parse(tag: &str) -> Option<Locale> {
        let tag = tag.trim().to_ascii_lowercase();
        if tag.starts_with("pt") {
            Some(Locale::PtBr)
        } else if tag.starts_with("en") {
            Some(Locale::En)
        } else {
            None
        }
    }

    /// The application's language, from `APP_LOCALE`.
    pub fn app() -> Locale {
        std::env::var("APP_LOCALE")
            .ok()
            .and_then(|tag| Locale::parse(&tag))
            .unwrap_or_default()
    }

    /// The language of the request or job at hand: the visitor's, once `use_visitor_locale` has
    /// run, and the application's everywhere else.
    pub fn current() -> Locale {
        laravel::context::get_hidden::<String>(LOCALE_CONTEXT)
            .and_then(|tag| Locale::parse(&tag))
            .unwrap_or_else(Locale::app)
    }

    /// The visitor's chosen language, or the application's until they choose one.
    pub fn for_session(session: &Session) -> Locale {
        session
            .get::<String>("locale")
            .and_then(|tag| Locale::parse(&tag))
            .unwrap_or_else(Locale::app)
    }

    pub fn lines(self) -> &'static HashMap<String, String> {
        static LINES: OnceLock<HashMap<Locale, HashMap<String, String>>> = OnceLock::new();

        &LINES.get_or_init(|| {
            let mut all: HashMap<Locale, HashMap<String, String>> = HashMap::new();
            for (locale, json) in FILES {
                let lines: HashMap<String, String> =
                    serde_json::from_str(json).expect("translation files are valid JSON objects of strings");
                all.entry(locale).or_default().extend(lines);
            }
            all
        })[&self]
    }
}

/// Translates `key`, filling `:name` placeholders. An unknown key is returned as is.
pub fn trans(locale: Locale, key: &str, params: &[(&str, &str)]) -> String {
    let mut text = locale.lines().get(key).cloned().unwrap_or_else(|| key.to_string());
    // Longest names first, so `:dock` doesn't eat the start of `:docks`.
    let mut params = params.to_vec();
    params.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    for (name, value) in params {
        text = text.replace(&format!(":{name}"), value);
    }

    text
}

/// Where `use_visitor_locale` keeps the request's language in the context.
pub const LOCALE_CONTEXT: &str = "locale";

/// An error message in the reader's language, for `thiserror` attributes.
pub fn error(key: &str, params: &[(&str, &str)]) -> String {
    trans(Locale::current(), key, params)
}

/// Text stored to be shown later, in whichever language the reader uses: a translation key with
/// parameters, which may themselves be texts. Plain strings are kept for data that isn't
/// translated, such as product names, and for rows written before translations existed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    Phrase {
        key: String,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        params: BTreeMap<String, Text>,
    },
    Plain(String),
}

impl Text {
    pub fn key(key: impl Into<String>) -> Self {
        Text::Phrase {
            key: key.into(),
            params: BTreeMap::new(),
        }
    }

    pub fn with(mut self, name: &str, value: impl Into<Text>) -> Self {
        if let Text::Phrase { params, .. } = &mut self {
            params.insert(name.to_string(), value.into());
        }
        self
    }

    pub fn render(&self, locale: Locale) -> String {
        match self {
            Text::Plain(text) => text.clone(),
            Text::Phrase { key, params } => {
                let rendered: Vec<(String, String)> = params
                    .iter()
                    .map(|(name, value)| (name.clone(), value.render(locale)))
                    .collect();
                let params: Vec<(&str, &str)> = rendered.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
                trans(locale, key, &params)
            }
        }
    }
}

impl Default for Text {
    fn default() -> Self {
        Text::Plain(String::new())
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Text::Plain(text.to_string())
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Text::Plain(text)
    }
}

impl From<u32> for Text {
    fn from(number: u32) -> Self {
        Text::Plain(number.to_string())
    }
}

impl From<i32> for Text {
    fn from(number: i32) -> Self {
        Text::Plain(number.to_string())
    }
}
