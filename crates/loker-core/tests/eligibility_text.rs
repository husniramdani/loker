use loker_core::eligibility_text::{narrow, open_wider, stated};
use loker_core::model::Workplace;
use loker_core::normalize::eligibility_from_text;

#[test]
fn a_fully_remote_line_overrides_an_onsite_flag() {
    let cases: &[(&str, Workplace)] = &[
        // True Talent Solutions Partners on Ashby: OnSite, New York.
        (
            "### Location\n\nFully remote, United States. Primary location: New York, New York.",
            Workplace::Remote,
        ),
        ("This role is fully remote.", Workplace::Remote),
        (
            "### Location\n\nOn-site in New York, New York, United States.",
            Workplace::Onsite,
        ),
        ("We are not a fully remote company.", Workplace::Onsite),
        ("This role is not fully remote.", Workplace::Onsite),
        ("**Perks**\n- Fully remote Fridays", Workplace::Onsite),
    ];
    for &(text, want) in cases {
        let mut e = eligibility_from_text("New York", Some(false));
        narrow(&mut e, text, false);
        assert_eq!(e.workplace, want, "{text:?}: {e:?}");
        if want == Workplace::Remote {
            assert_eq!(
                (e.onsite_city.as_deref(), e.countries.as_slice()),
                (None, ["US".to_string()].as_slice()),
                "{text:?}"
            );
        }
    }
}

/// Miratech's (SmartRecruiters) benefits and company sections: perks and
/// company talk, not who may apply; the job lists Chennai, India only.
const MIRATECH: &str = "\
**We offer:**

*   **Culture of Relentless Performance:** join an unstoppable technology development team with a 99% project success rate.
*   **Work From Anywhere Culture:** make the most of the flexibility that comes with remote work.
*   **Global Impact:** collaborate on impactful projects for top global clients and shape the future of industries.

### Company Description

Miratech helps visionaries change the world. We are a global IT services and consulting company.
 Miratech has coverage across 5 continents and operates in 25 countries around the world.
";

#[test]
fn perks_and_company_talk_do_not_open_a_listed_place() {
    let cases: &[(&str, bool)] = &[
        (MIRATECH, false),
        ("Benefits:\n- Work from anywhere\n- Health insurance", false),
        ("**Perks**\n* Work from anywhere for 4 weeks a year", false),
        ("Work from anywhere for up to 30 days.", false),
        ("We have a work from anywhere policy.", false),
        ("## About Acme\nOur people work from anywhere.", false),
        // True positives: statements about who may apply.
        ("Work from anywhere.", true),
        ("## About the role\nYou can work from anywhere.", true),
        (
            "**We offer:**\n* Health insurance\n\n## Requirements\nWork from anywhere.",
            true,
        ),
        ("We hire anywhere.", true),
        ("Remote worldwide, no geographic restrictions.", true),
        (
            "### Company Description\nWe are fully remote and hiring globally.",
            true,
        ),
    ];
    for &(text, want) in cases {
        assert_eq!(open_wider(text), want, "{text:?}");
    }
}

type Case = (&'static str, &'static [&'static str], Option<(f64, f64)>);

#[test]
fn places_and_hours_read_from_descriptions() {
    let cases: &[Case] = &[
        (
            "Location: Fully remote, based in Colombia, Mexico, or Argentina.",
            &["AR", "CO", "MX"],
            None,
        ),
        ("Fully remote within the U.S.", &["US"], None),
        ("You will work remotely from Bulgaria.", &["BG"], None),
        (
            "Must be eligible to live and work in the United States.",
            &["US"],
            None,
        ),
        ("This position is remotely based in Kansas.", &["US"], None),
        ("Remote role based in Latin America.", &["LATAM"], None),
        (
            "Located in CET timezone (+/- 3 hours), we can't consider other time zones.",
            &[],
            Some((-2.0, 4.0)),
        ),
        (
            "Work hours: within 2 hours of EST.",
            &[],
            Some((-7.0, -3.0)),
        ),
        (
            "Candidates must be located in and authorized to work in the United States.",
            &["US"],
            None,
        ),
        (
            "This role is open for candidates residing in the following US states: Maine, Vermont, Ohio.",
            &["US"],
            None,
        ),
        (
            "You are based in any city within Italy or Spain, with a valid right to work.",
            &["ES", "IT"],
            None,
        ),
        (
            "We're currently hiring for this role in Canada or the United States.",
            &["CA", "US"],
            None,
        ),
        (
            "Remote, with required availability within CET plus or minus three hours.",
            &[],
            Some((-2.0, 4.0)),
        ),
        ("**Location:** Remote – LATAM", &["LATAM"], None),
        (
            "Sourcing Location : South Africa/Philippines",
            &["PH", "ZA"],
            None,
        ),
        (
            "Location: Bangladesh, India, Pakistan, Indonesia",
            &["BD", "ID", "IN", "PK"],
            None,
        ),
        ("Office location: Berlin", &[], None),
        ("Location: San Francisco or Singapore", &[], None),
        ("Location: Remote", &[], None),
        ("Our team is based in Berlin.", &[], None),
        ("We serve customers based in the US.", &[], None),
        (
            "This role must be performed outside the United States.",
            &[],
            None,
        ),
        (
            "If you live in the Bay Area, you're welcome to use our SF office.",
            &[],
            None,
        ),
        ("Ideal for people who live in is on the list.", &[], None),
    ];
    for &(text, places, hours) in cases {
        let s = stated(text);
        let got: Vec<String> = s
            .iter()
            .flat_map(|s| s.regions.iter().chain(&s.countries).cloned())
            .collect();
        assert_eq!(got, places, "{text}");
        let tz = s.and_then(|s| s.tz).map(|w| (w.from, w.to));
        assert_eq!(tz, hours, "{text}");
    }
}

#[test]
fn a_later_city_keeps_the_country() {
    let s =
        stated("Must be based in the United States. Based in New York, you will lead the team.")
            .unwrap();
    assert!(
        !s.only_cities,
        "a city read after a country doesn't make the job only a city: {s:?}"
    );
    assert!(
        stated("Based in Berlin, you will lead the team.")
            .unwrap()
            .only_cities
    );
}

#[test]
fn no_geographical_restrictions_is_worldwide() {
    assert!(
        stated("Fully remote position with no geographical restrictions.")
            .unwrap()
            .worldwide
    );
}
