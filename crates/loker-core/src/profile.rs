use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use regex::{Regex, RegexBuilder};
use serde::Deserialize;

use crate::api::MinVerdict;
use crate::model::{LanguageLevel, LanguageNeed, Seniority};
use crate::role::RoleFilter;

pub const DEFAULT_MIN_SCORE: u32 = 3;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub country: String,
    pub tz: Option<f64>,
    #[serde(default)]
    pub accept_onsite_in: Vec<String>,
    /// Countries (ISO codes or names) where any on-site or hybrid job is
    /// accepted; held as ISO 3166-1 alpha-2 after parsing.
    #[serde(default)]
    pub accept_onsite_countries: Vec<String>,
    /// On-site or hybrid jobs in other countries: `yes` when the posting
    /// sponsors a visa, `maybe` when only in some cases, `unknown` when it
    /// doesn't say, `no` when it won't.
    #[serde(default)]
    pub relocate_with_sponsorship: bool,
    pub years: Option<u8>,
    #[serde(default)]
    pub roles: Vec<RoleFilter>,
    #[serde(default)]
    pub avoid_seniority: Vec<Seniority>,
    /// Companies `match` leaves out, by exact name (case and spacing aside).
    #[serde(default)]
    pub avoid_companies: Vec<String>,
    #[serde(default = "default_min_verdict")]
    pub min_verdict: MinVerdict,
    pub posted_within_days: Option<u32>,
    #[serde(default = "default_min_score")]
    pub min_score: u32,
    /// Languages spoken, by ISO 639-1 code, to a level; a language not
    /// listed is not spoken. Without the table, languages filter nothing.
    #[serde(default)]
    pub languages: Option<BTreeMap<String, LanguageLevel>>,
    pub skills: Skills,
    #[serde(default)]
    pub aliases: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skills {
    #[serde(default)]
    pub core: Vec<String>,
    #[serde(default)]
    pub strong: Vec<String>,
    #[serde(default)]
    pub familiar: Vec<String>,
}

fn default_min_verdict() -> MinVerdict {
    MinVerdict::Maybe
}

fn default_min_score() -> u32 {
    DEFAULT_MIN_SCORE
}

impl Skills {
    pub fn weighted(&self) -> impl Iterator<Item = (&str, u32)> {
        self.core
            .iter()
            .map(|s| (s.as_str(), 3))
            .chain(self.strong.iter().map(|s| (s.as_str(), 2)))
            .chain(self.familiar.iter().map(|s| (s.as_str(), 1)))
    }
}

/// A company name as `avoid_companies` and posting folding compare it:
/// lower case, spaces collapsed.
pub fn company_key(name: &str) -> String {
    name.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

impl Profile {
    /// `None` when the job requires a language the profile doesn't speak;
    /// otherwise the requirements above the profile's level.
    pub fn language_gaps(&self, needs: &[LanguageNeed]) -> Option<Vec<LanguageNeed>> {
        let Some(spoken) = &self.languages else {
            return Some(Vec::new());
        };
        let mut gaps = Vec::new();
        for need in needs
            .iter()
            .filter(|n| n.level > LanguageLevel::NotRequired)
        {
            match spoken.get(&need.language) {
                None | Some(LanguageLevel::NotRequired) => return None,
                Some(have) if *have < need.level => gaps.push(need.clone()),
                Some(_) => {}
            }
        }
        Some(gaps)
    }
}

pub fn path(home: &Path) -> PathBuf {
    home.join("profile.toml")
}

pub fn parse(text: &str) -> anyhow::Result<Profile> {
    let mut profile: Profile = toml::from_str(text)?;
    for c in &mut profile.accept_onsite_countries {
        let Some(code) = crate::country::to_alpha2(c) else {
            bail!("accept_onsite_countries: unknown country `{c}` (use an ISO code, e.g. JP)");
        };
        *c = code.to_string();
    }
    if profile.skills.weighted().next().is_none() {
        bail!("[skills] lists no skills: add some to core, strong or familiar");
    }
    if let Some(code) = profile
        .languages
        .iter()
        .flat_map(|l| l.keys())
        .find(|c| c.len() != 2 || !c.bytes().all(|b| b.is_ascii_lowercase()))
    {
        bail!("[languages]: `{code}` is not an ISO 639-1 code (use en, ja, ...)");
    }
    if crate::country::to_alpha2(&profile.country).is_none() {
        bail!(
            "unknown country `{}` (use an ISO code, e.g. JP)",
            profile.country
        );
    }
    Ok(profile)
}

pub fn load(home: &Path) -> anyhow::Result<Option<Profile>> {
    let path = path(home);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    parse(&text)
        .map(Some)
        .with_context(|| format!("in {}", path.display()))
}

pub fn init(home: &Path) -> anyhow::Result<PathBuf> {
    let path = path(home);
    if path.exists() {
        bail!("{} already exists", path.display());
    }
    std::fs::create_dir_all(home)?;
    std::fs::write(&path, TEMPLATE)?;
    Ok(path)
}

pub struct SkillMatcher {
    pattern: Regex,
    term_skill: HashMap<String, usize>,
    skills: Vec<(String, u32)>,
}

impl SkillMatcher {
    pub fn new(profile: &Profile) -> anyhow::Result<Self> {
        let mut skills: Vec<(String, u32)> = Vec::new();
        let mut term_skill: HashMap<String, usize> = HashMap::new();
        for (name, weight) in profile.skills.weighted() {
            let name = name.trim();
            if name.is_empty() || skills.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
                continue;
            }
            let index = skills.len();
            skills.push((name.to_string(), weight));
            let aliases = profile
                .aliases
                .iter()
                .filter(|(skill, _)| skill.trim().eq_ignore_ascii_case(name))
                .flat_map(|(_, terms)| terms.iter().map(String::as_str));
            for term in std::iter::once(name).chain(aliases) {
                let term = term.trim().to_lowercase();
                if !term.is_empty() {
                    term_skill.entry(term).or_insert(index);
                }
            }
        }
        if skills.is_empty() {
            bail!("the profile lists no skills");
        }
        let mut terms: Vec<&String> = term_skill.keys().collect();
        terms.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
        let alternation = terms
            .iter()
            .map(|t| regex::escape(t))
            .collect::<Vec<_>>()
            .join("|");
        let pattern = RegexBuilder::new(&alternation)
            .case_insensitive(true)
            .size_limit(1 << 24)
            .build()?;
        Ok(Self {
            pattern,
            term_skill,
            skills,
        })
    }

    fn found(&self, text: &str, hits: &mut [bool]) {
        let mut at = 0;
        while let Some(m) = self.pattern.find_at(text, at) {
            let before = text[..m.start()].chars().next_back();
            let mut after = text[m.end()..].chars();
            let next = after.next();
            let ends_word = match next {
                Some('s' | 'S') => !after.next().is_some_and(char::is_alphanumeric),
                Some(c) => !c.is_alphanumeric(),
                None => true,
            };
            let term = m.as_str();
            let starts_clean = !term.starts_with(char::is_alphanumeric)
                || !before.is_some_and(char::is_alphanumeric);
            let ends_clean = !term.ends_with(char::is_alphanumeric) || ends_word;
            if starts_clean
                && ends_clean
                && let Some(&skill) = self.term_skill.get(&term.to_lowercase())
            {
                hits[skill] = true;
                at = m.end();
            } else {
                at = m.start() + term.chars().next().map_or(1, char::len_utf8);
            }
        }
    }

    pub fn score(&self, title: &str, body: &str) -> (u32, Vec<String>) {
        let mut in_title = vec![false; self.skills.len()];
        let mut in_body = vec![false; self.skills.len()];
        self.found(title, &mut in_title);
        self.found(body, &mut in_body);
        let mut matched: Vec<(u32, &str)> = self
            .skills
            .iter()
            .enumerate()
            .filter_map(|(i, (name, weight))| {
                if in_title[i] {
                    Some((weight * 2, name.as_str()))
                } else if in_body[i] {
                    Some((*weight, name.as_str()))
                } else {
                    None
                }
            })
            .collect();
        matched.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
        (
            matched.iter().map(|(points, _)| points).sum(),
            matched.into_iter().map(|(_, n)| n.to_string()).collect(),
        )
    }
}

pub const TEMPLATE: &str = r#"# Job-hunting profile, from Husni Ramdani's CV (Software Engineer, 7 years).
# `loker match` reads it: who can apply (country, tz, on-site cities), what to
# drop (years, roles, levels, age) and how to rank (skills).

country = "JP"                 # based in Osaka, Japan
tz = 9                         # UTC+9
accept_onsite_in = ["Osaka", "Osaka-shi", "Osaka Prefecture", "大阪", "大阪府", "大阪市"]
# accept_onsite_countries = ["JP"]   # any on-site or hybrid job in these countries
# relocate_with_sponsorship = true   # on-site elsewhere: yes if the posting sponsors
#                                    # a visa, maybe if only sometimes, unknown if it
#                                    # doesn't say, no if it won't
years = 7                      # drops jobs that ask for more
roles = ["frontend", "fullstack", "software", "product_engineer", "mobile", "ai_engineering", "design_engineer"]
avoid_seniority = ["intern", "junior", "executive"]
# avoid_companies = ["Example Corp"]  # left out of match, by exact name (case aside)
min_verdict = "maybe"          # "yes" keeps only jobs that say you can apply from Japan
posted_within_days = 45
min_score = 3                  # at least one core skill, or a strong plus a familiar one

# Languages you speak, by ISO 639-1 code: basic, conversational, business
# (also "professional"), fluent or native. `loker match` drops a job that
# requires a language not listed here and flags one that asks for more than
# your level. Remove the table to filter on nothing.
[languages]
en = "professional"

# A skill in the job title counts twice its weight; in the description or tags
# once. Matching ignores case, needs whole words (Java is not JavaScript) and
# takes a plural "s".
[skills]
core = [                       # weight 3
  "React", "TypeScript", "JavaScript", "Next.js", "Node.js", "Vite",
  "React Native", "Frontend",
]
strong = [                     # weight 2
  "Full Stack", "Vue.js", "Nuxt", "Redux", "TanStack Query", "XState", "MobX",
  "Pinia", "Tailwind CSS", "shadcn", "Jest", "Vitest", "Playwright",
  "Spring Boot", "Java", "PostgreSQL", "WebRTC", "WebSocket", "AI Agent",
  "LLM", "MCP", "Mastra", "Vercel AI SDK", "OpenAI", "Design System",
  "Core Web Vitals",
]
familiar = [                   # weight 1
  "Python", "Express.js", "Redis", "MySQL", "MongoDB", "SQLite", "Prisma",
  "Drizzle", "Docker", "Kubernetes", "GitHub Actions", "AWS", "Supabase",
  "Cloudflare", "SCSS", "Ant Design", "Mantine", "Radix UI", "REST API",
  "Web Security", "Lighthouse", "Shadow DOM", "Astro", "Agile",
]

# Other spellings of a skill, matched the same way.
[aliases]
"React" = ["React.js", "ReactJS"]
"JavaScript" = ["JS", "ES6"]
"TypeScript" = ["TS"]
"Next.js" = ["NextJS", "Next js"]
"Node.js" = ["NodeJS", "Node"]
"Frontend" = ["Front-end", "Front end"]
"Full Stack" = ["Fullstack", "Full-stack"]
"Vue.js" = ["Vue", "VueJS", "Vue 3"]
"Nuxt" = ["Nuxt.js", "NuxtJS"]
"TanStack Query" = ["React Query"]
"Tailwind CSS" = ["Tailwind", "TailwindCSS"]
"shadcn" = ["shadcn/ui"]
"Spring Boot" = ["Spring Framework"]
"PostgreSQL" = ["Postgres"]
"WebSocket" = ["Socket.IO"]
"AI Agent" = ["Agentic", "LLM Agent", "Generative AI", "GenAI"]
"LLM" = ["Large Language Model"]
"MCP" = ["Model Context Protocol"]
"OpenAI" = ["Azure OpenAI", "ChatGPT", "GPT-4"]
"Design System" = ["Component Library"]
"Core Web Vitals" = ["Web Performance", "Web Vitals"]
"Express.js" = ["ExpressJS"]
"Kubernetes" = ["k8s"]
"GitHub Actions" = ["CI/CD"]
"AWS" = ["Amazon Web Services"]
"Ant Design" = ["antd"]
"REST API" = ["RESTful"]
"Web Security" = ["XSS", "CSRF", "CSP"]
"Agile" = ["Scrum"]
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn matcher(toml: &str) -> SkillMatcher {
        SkillMatcher::new(&parse(toml).unwrap()).unwrap()
    }

    #[test]
    fn the_template_parses() {
        let p = parse(TEMPLATE).unwrap();
        assert_eq!(p.country, "JP");
        assert!(SkillMatcher::new(&p).is_ok());
    }

    #[test]
    fn skills_match_whole_words_and_weigh_the_title_double() {
        let m = matcher(
            r#"country = "JP"
[skills]
core = ["React", "Next.js"]
strong = ["Java", "WebSocket"]
familiar = ["Go", "C++"]
[aliases]
"React" = ["ReactJS"]
"#,
        );
        let cases: &[(&str, &str, u32, &[&str])] = &[
            (
                "Frontend Engineer",
                "We use React and Next.js.",
                6,
                &["Next.js", "React"],
            ),
            ("React Developer", "", 6, &["React"]),
            ("Engineer", "JavaScript and TypeScript", 0, &[]),
            ("Engineer", "Java, Spring", 2, &["Java"]),
            ("Engineer", "ReactJS hooks", 3, &["React"]),
            ("Engineer", "realtime WebSockets", 2, &["WebSocket"]),
            ("Engineer", "nextjs", 0, &[]),
            ("Engineer", "a good fit", 0, &[]),
            ("Engineer", "Go, C++ and golang", 2, &["C++", "Go"]),
            ("Engineer", "preact", 0, &[]),
        ];
        for (title, body, score, matched) in cases {
            let (s, got) = m.score(title, body);
            let got: Vec<&str> = got.iter().map(String::as_str).collect();
            assert_eq!((s, got.as_slice()), (*score, *matched), "{title} / {body}");
        }
    }

    #[test]
    fn a_language_not_spoken_drops_the_job_and_a_higher_level_flags_it() {
        use LanguageLevel::*;
        let need = |language: &str, level| LanguageNeed {
            language: language.into(),
            level,
            evidence: String::new(),
        };
        let p = parse(
            "country = \"JP\"\n[languages]\nen = \"professional\"\n[skills]\ncore = [\"React\"]\n",
        )
        .unwrap();
        assert_eq!(p.languages.as_ref().unwrap()["en"], Business);
        assert!(p.language_gaps(&[need("ja", Business)]).is_none());
        assert!(p.language_gaps(&[need("ja", Basic)]).is_none());
        assert_eq!(
            p.language_gaps(&[need("ja", NotRequired), need("en", Business)]),
            Some(vec![])
        );
        assert_eq!(
            p.language_gaps(&[need("en", Fluent)]),
            Some(vec![need("en", Fluent)])
        );
        let open = parse("country = \"JP\"\n[skills]\ncore = [\"React\"]\n").unwrap();
        assert_eq!(open.language_gaps(&[need("ja", Native)]), Some(vec![]));
        assert!(
            parse("country = \"JP\"\n[languages]\nenglish = \"fluent\"\n[skills]\ncore = [\"React\"]\n")
                .is_err()
        );
    }

    #[test]
    fn a_profile_without_skills_or_country_is_refused() {
        assert!(parse("country = \"JP\"\n[skills]\n").is_err());
        assert!(parse("country = \"Narnia\"\n[skills]\ncore = [\"React\"]\n").is_err());
    }
}
