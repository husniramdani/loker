use std::sync::LazyLock;

use regex::Regex;

use crate::model::{LanguageLevel, LanguageNeed};
use crate::posting::{PREFERRED, Posting, Section, sentences};

pub const JAPANESE: &str = "ja";
pub const ENGLISH: &str = "en";

static JAPANESE_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bjapanese\b|日本語|\bJLPT\b|日本語能力試験").unwrap());

static ENGLISH_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\benglish\b|英語|\bTOEIC\b|\bTOEFL\b|\bIELTS\b").unwrap());

static NOT_NEEDED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:no|without)\s+(?:\w+\s+){0,2}?(?:japanese|english)\b(?:\s+(?:skills?|ability|language|proficiency))?\s*(?:is\s+|are\s+)?(?:required|needed|necessary)?|\b(?:japanese|english)\b(?:\s+(?:language\s+)?(?:skills?|ability|proficiency))?\s+(?:is\s+|are\s+)?(?:not|n't)\s+(?:\w+\s+)?(?:required|needed|necessary|a requirement)|\bdon'?t\s+(?:need|have)\s+to\s+speak\s+(?:japanese|english)|(?:日本語|英語)(?:能力|力|スキル)?(?:は)?[:：\s]*(?:不問|不要|必要(?:ありません|ない|なし))").unwrap()
});

static PLUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)歓迎|尚可|優遇|あれば|望ましい|\bwelcome\b|\bhelpful\b|\bbeneficial\b|\bappreciated\b").unwrap()
});

static EITHER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:japanese|english)\b\s+(?:and/)?or\s+(?:\w+\s+){0,2}?\b(?:japanese|english)\b|(?:日本語|英語)(?:\S{0,10})?(?:または|もしくは|か|or)(?:\S{0,10})?(?:日本語|英語)|\beither\b").unwrap()
});

static NATIVE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bnative\b|ネイティブ|母国語|母語").unwrap());
static FLUENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bfluen(?:t|cy|tly)\b|\bJLPT\s*N1\b|\bN1\b|流暢|堪能").unwrap()
});
static BUSINESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bbusiness[- ]level\b|\bbusiness\s+(?:japanese|english)\b|\b(?:japanese|english)\b[^.,;]{0,20}\bbusiness\b|\bprofessional(?:\s+working)?\s+(?:proficiency|level)\b|\bprofessional\s+(?:japanese|english)\b|\badvanced\b|\bJLPT\s*N2\b|\bN2\b|ビジネス").unwrap()
});
static CONVERSATIONAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bconversational\b|\bintermediate\b|\bdaily conversation\b|\bJLPT\s*N3\b|\bN3\b|日常会話").unwrap()
});
static BASIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bbasic\b|\bbeginner\b|\belementary\b|\bJLPT\s*N[45]\b|\bN[45]\b|初級|基礎")
        .unwrap()
});
static REQUIRED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\bjapanese\b|\benglish\b|日本語|英語)[^.。]{0,25}?(?:\brequir\w*|\bmust\b|\bmandatory\b|\bessential\b|\bnecessary\b|必須|必要)|(?:\brequir\w*|\bneed\w*|\bmust (?:have|be able to|speak)|\bability to (?:speak|communicate|read|write)|\bproficien\w*(?:\s+in)?|\b(?:speak|communicate|read|write)s?\s+(?:\w+\s+){0,2}?in)\s+(?:\w+\s+){0,3}?(?:japanese|english)\b|(?:日本語|英語)[^。]{0,10}(?:話せる|できる)").unwrap()
});

/// A clause that is only a language's name ("Japanese", "Japanese language").
static BARE_LANGUAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:japanese|english|日本語|英語)(?:\s+(?:language|skills?))?\.?$").unwrap()
});

static CLAUSE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[,;、，；/／]|\s+and\s+|と").unwrap());

const JAPANESE_SCRIPT_SHARE: f64 = 0.3;

/// The languages a parsed posting requires, or says are not needed; empty
/// when it says nothing. "Nice to have" is not a requirement, and a posting
/// written in Japanese requires Japanese unless it says otherwise.
pub fn read(title: &str, posting: Option<&Posting>) -> Vec<LanguageNeed> {
    let mut found: Vec<LanguageNeed> = Vec::new();
    if let Some(need) = from_title(title) {
        found.push(need);
    }
    let Some(posting) = posting else {
        return found;
    };
    for line in &posting.lines {
        if !JAPANESE_WORD.is_match(&line.text) && !ENGLISH_WORD.is_match(&line.text) {
            continue;
        }
        for sentence in sentences(&line.text)
            .into_iter()
            .flat_map(|s| s.split('。'))
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.ends_with('?') && s.chars().count() <= 400)
        {
            for need in read_sentence(sentence, line.section) {
                merge(&mut found, need);
            }
        }
    }
    if !found.iter().any(|n| n.language == JAPANESE) && written_in_japanese(posting) {
        found.push(LanguageNeed {
            language: JAPANESE.into(),
            level: LanguageLevel::Business,
            evidence: "posting is written in Japanese".into(),
        });
    }
    found.sort_by(|a, b| a.language.cmp(&b.language));
    found
}

pub fn languages_from_text(title: &str, text: &str) -> Vec<LanguageNeed> {
    read(title, Some(&Posting::parse(text)))
}

fn from_title(title: &str) -> Option<LanguageNeed> {
    static SPEAKER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\bjapanese[- ]speak\w*|\bjapanese\s+(?:speaker|bilingual)|\bbilingual\b[^,]{0,20}\bjapanese\b|日本語").unwrap()
    });
    SPEAKER.find(title).map(|_| LanguageNeed {
        language: JAPANESE.into(),
        level: LanguageLevel::Business,
        evidence: format!("title: {title}"),
    })
}

fn read_sentence(sentence: &str, section: Section) -> Vec<LanguageNeed> {
    let evidence: String = sentence.chars().take(200).collect();
    let mentions: Vec<&str> = [
        (JAPANESE, JAPANESE_WORD.is_match(sentence)),
        (ENGLISH, ENGLISH_WORD.is_match(sentence)),
    ]
    .into_iter()
    .filter_map(|(code, named)| named.then_some(code))
    .collect();
    if NOT_NEEDED.is_match(sentence) {
        return not_needed(sentence)
            .into_iter()
            .map(|language| LanguageNeed {
                language: language.into(),
                level: LanguageLevel::NotRequired,
                evidence: evidence.clone(),
            })
            .collect();
    }
    if section == Section::Preferred
        || PREFERRED.is_match(sentence)
        || PLUS.is_match(sentence)
        || (mentions.len() > 1 && EITHER.is_match(sentence))
    {
        return Vec::new();
    }
    let clauses: Vec<&str> = CLAUSE.split(sentence).collect();
    let alone = mentions.len() == 1;
    mentions
        .into_iter()
        .filter_map(|language| {
            let word: &Regex = if language == JAPANESE {
                &JAPANESE_WORD
            } else {
                &ENGLISH_WORD
            };
            let at = clauses.iter().position(|c| word.is_match(c));
            let clause = at.map_or("", |i| clauses[i]);
            // "Fluent English and Japanese": a bare language after another
            // one shares its level.
            let shared = at
                .filter(|&i| i > 0 && BARE_LANGUAGE.is_match(clause.trim()))
                .and_then(|i| stated_level(clauses[i - 1]));
            let level = stated_level(clause)
                .or(shared)
                .or_else(|| alone.then(|| stated_level(sentence)).flatten())
                .or_else(|| {
                    REQUIRED
                        .is_match(sentence)
                        .then_some(LanguageLevel::Business)
                })?;
            Some(LanguageNeed {
                language: language.into(),
                level,
                evidence: evidence.clone(),
            })
        })
        .collect()
}

fn not_needed(sentence: &str) -> Vec<&'static str> {
    let m = NOT_NEEDED.find(sentence).map_or("", |m| m.as_str());
    let mut out = Vec::new();
    if JAPANESE_WORD.is_match(m) {
        out.push(JAPANESE);
    }
    if ENGLISH_WORD.is_match(m) {
        out.push(ENGLISH);
    }
    out
}

fn stated_level(text: &str) -> Option<LanguageLevel> {
    [
        (&NATIVE, LanguageLevel::Native),
        (&FLUENT, LanguageLevel::Fluent),
        (&BUSINESS, LanguageLevel::Business),
        (&CONVERSATIONAL, LanguageLevel::Conversational),
        (&BASIC, LanguageLevel::Basic),
    ]
    .into_iter()
    .find_map(|(pattern, level)| pattern.is_match(text).then_some(level))
}

fn merge(found: &mut Vec<LanguageNeed>, need: LanguageNeed) {
    match found.iter_mut().find(|n| n.language == need.language) {
        None => found.push(need),
        Some(n) if n.level == LanguageLevel::NotRequired => {}
        Some(n) if need.level > n.level || need.level == LanguageLevel::NotRequired => *n = need,
        Some(_) => {}
    }
}

fn written_in_japanese(posting: &Posting) -> bool {
    let (mut japanese, mut letters) = (0usize, 0usize);
    for c in posting.lines.iter().flat_map(|l| l.text.chars()) {
        if is_japanese(c) {
            japanese += 1;
            letters += 1;
        } else if c.is_alphabetic() {
            letters += 1;
        }
    }
    letters >= 40 && japanese as f64 >= JAPANESE_SCRIPT_SHARE * letters as f64
}

fn is_japanese(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff66}'..='\u{ff9f}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use LanguageLevel::*;

    fn needs(text: &str) -> Vec<(String, LanguageLevel)> {
        languages_from_text("Engineer", text)
            .into_iter()
            .map(|n| (n.language, n.level))
            .collect()
    }

    #[test]
    fn requirements_are_read_from_real_phrasings() {
        let ja = |l| vec![(JAPANESE.to_string(), l)];
        let en = |l| vec![(ENGLISH.to_string(), l)];
        let cases: Vec<(&str, Vec<(String, LanguageLevel)>)> = vec![
            ("- Business-level Japanese", ja(Business)),
            ("JLPT N2 or above", ja(Business)),
            ("JLPT N1 required.", ja(Fluent)),
            ("Japanese is a plus.", vec![]),
            ("Japanese language skills are a plus", vec![]),
            ("No Japanese required.", ja(NotRequired)),
            ("Japanese is not required for this role.", ja(NotRequired)),
            ("日本語ビジネスレベル", ja(Business)),
            ("日本語能力不問", ja(NotRequired)),
            ("日本語：日常会話レベル", ja(Conversational)),
            ("日本語ネイティブレベル必須", ja(Native)),
            ("Fluent English", en(Fluent)),
            ("You must be fluent in English.", en(Fluent)),
            (
                "Native-level Japanese and business-level English.",
                vec![
                    (ENGLISH.to_string(), Business),
                    (JAPANESE.to_string(), Native),
                ],
            ),
            (
                "You must be comfortable working at a Japanese company.",
                vec![],
            ),
            ("Ability to communicate in Japanese.", ja(Business)),
            ("Japanese language skills (JLPT N3)", ja(Conversational)),
            ("English or Japanese at a business level.", vec![]),
            ("Our team speaks English and Japanese.", vec![]),
            ("We build tools for Japanese restaurants.", vec![]),
            (
                "We are a business software company serving English schools.",
                vec![],
            ),
            ("## Nice to have\n- Business-level Japanese", vec![]),
            ("英語力歓迎", vec![]),
            ("Must have JLPT N2 or higher.", ja(Business)),
            ("Professional working proficiency in English", en(Business)),
            ("日本語：不問", ja(NotRequired)),
            ("Japanese language ability is not required", ja(NotRequired)),
            ("Japanese (conversational) is preferred", vec![]),
            ("英語：ビジネスレベル以上", en(Business)),
            // ClickHouse: one level word for a list of languages.
            (
                "*   Fluent English and Japanese",
                vec![
                    (ENGLISH.to_string(), Fluent),
                    (JAPANESE.to_string(), Fluent),
                ],
            ),
            (
                "Business-level Japanese and English.",
                vec![
                    (ENGLISH.to_string(), Business),
                    (JAPANESE.to_string(), Business),
                ],
            ),
            ("Fluent English and Japanese is a plus.", vec![]),
        ];
        for (text, want) in cases {
            assert_eq!(needs(text), want, "{text}");
        }
    }

    #[test]
    fn a_posting_written_in_japanese_requires_japanese_unless_it_says_otherwise() {
        let japanese = "私たちは大阪のスタートアップです。フロントエンドエンジニアを募集しています。ReactとTypeScriptを使った開発をお任せします。";
        let got = languages_from_text("Engineer", japanese);
        assert_eq!(
            (
                got[0].language.as_str(),
                got[0].level,
                got[0].evidence.as_str()
            ),
            (JAPANESE, Business, "posting is written in Japanese")
        );
        let not_needed = format!("{japanese}\n日本語不問です。");
        assert_eq!(
            needs(&not_needed),
            vec![(JAPANESE.to_string(), NotRequired)]
        );
        assert!(needs("Build React apps with TypeScript for our team in Osaka.").is_empty());
    }

    #[test]
    fn a_title_naming_japanese_requires_it() {
        let got = read("Japanese-speaking Account Manager", None);
        assert_eq!(
            (got[0].language.as_str(), got[0].level),
            (JAPANESE, Business)
        );
    }
}
