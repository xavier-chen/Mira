// The locale is fixed for the lifetime of a Mira instance, including its workers.
use std::sync::LazyLock;

fn is_chinese(locale: &str) -> bool {
    locale
        .split(['-', '_', '.', ':', '@'])
        .next()
        .is_some_and(|v| v.eq_ignore_ascii_case("zh"))
}

pub fn chinese() -> bool {
    static CHINESE: LazyLock<bool> = LazyLock::new(|| {
        ["MIRA_LANG", "LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|v| !v.is_empty())
            .is_some_and(|v| is_chinese(&v))
    });
    *CHINESE
}

pub fn tr(english: &'static str, simplified: &'static str) -> &'static str {
    if chinese() {
        simplified
    } else {
        english
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locale_detection() {
        for locale in ["zh", "zh_CN.UTF-8", "zh-Hans", "zh:en_US"] {
            assert!(is_chinese(locale));
        }
        for locale in ["", "C.UTF-8", "en:zh", "de_DE", "en_US", "zho"] {
            assert!(!is_chinese(locale));
        }
    }
}
