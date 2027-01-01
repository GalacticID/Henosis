//! Bahasa. Menambah bahasa: taruh `lang/<kode>.json` di samping .exe (salin en.json lalu terjemahkan).
use std::collections::BTreeMap;

pub type Table = BTreeMap<String, String>;

const BUILTIN: [(&str, &str); 2] = [
    ("id", include_str!("../lang/id.json")),
    ("en", include_str!("../lang/en.json")),
];

pub struct I18n {
    langs: BTreeMap<String, Table>,
}

impl I18n {
    pub fn load(extra_dirs: &[std::path::PathBuf]) -> Self {
        let mut langs: BTreeMap<String, Table> = BUILTIN
            .iter()
            .map(|(code, text)| {
                (
                    (*code).to_string(),
                    serde_json::from_str(text).unwrap_or_default(),
                )
            })
            .collect();
        for dir in extra_dirs {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "json") {
                    continue;
                }
                let Some(code) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                // File rusak dilewati; kunci yang hilang jatuh ke bahasa Inggris.
                if let Some(table) = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| serde_json::from_str::<Table>(&t).ok())
                {
                    langs.entry(code.to_string()).or_default().extend(table);
                }
            }
        }
        Self { langs }
    }

    pub fn codes(&self) -> impl Iterator<Item = &String> {
        self.langs.keys()
    }

    pub fn name<'a>(&'a self, code: &'a str) -> &'a str {
        self.langs
            .get(code)
            .and_then(|t| t.get("language_name"))
            .map_or(code, String::as_str)
    }

    pub fn t<'a>(&'a self, lang: &str, key: &'a str) -> &'a str {
        [lang, "en"]
            .iter()
            .find_map(|l| self.langs.get(*l)?.get(key))
            .map_or(key, String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_languages_have_same_keys() {
        let id: Table = serde_json::from_str(BUILTIN[0].1).unwrap();
        let en: Table = serde_json::from_str(BUILTIN[1].1).unwrap();
        assert_eq!(id.keys().collect::<Vec<_>>(), en.keys().collect::<Vec<_>>());
    }
}
