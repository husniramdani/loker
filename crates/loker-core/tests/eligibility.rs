use loker_core::model::{Eligibility, Method, Sponsorship, Workplace};
use loker_core::normalize::eligibility_from_text;
use loker_core::verdict::{VerdictKind, Viewer, eligible_for, eligible_with_visa};

/// Workplace, on-site city, countries, the posting's sponsorship, verdict, reason.
type OnsiteCase<'a> = (
    Workplace,
    &'a str,
    &'a [&'a str],
    Option<Sponsorship>,
    VerdictKind,
    &'a str,
);

#[test]
fn onsite_by_country_and_relocation_with_sponsorship() {
    use Sponsorship::*;
    use VerdictKind::*;
    use Workplace::{Hybrid, Onsite};
    let viewer = Viewer {
        country: "JP".into(),
        accept_onsite_countries: vec!["JP".into(), "ID".into()],
        relocate_with_sponsorship: true,
        ..Viewer::default()
    };
    let job = |workplace, city: &str, countries: &[&str]| Eligibility {
        workplace,
        onsite_city: Some(city.into()),
        countries: countries.iter().map(|c| c.to_string()).collect(),
        ..Eligibility::unknown(Method::Source)
    };
    let cases: &[OnsiteCase] = &[
        (
            Hybrid,
            "Osaka, Japan",
            &["JP"],
            None,
            Yes,
            "Osaka, JP accepted onsite",
        ),
        (
            Onsite,
            "Tokyo, Japan",
            &["JP"],
            Some(NotOffered),
            Yes,
            "Tokyo, JP accepted onsite",
        ),
        (
            Onsite,
            "Jakarta, Indonesia",
            &["ID"],
            None,
            Yes,
            "Jakarta, ID accepted onsite",
        ),
        (
            Onsite,
            "Berlin, Germany",
            &["DE"],
            Some(Offered),
            Yes,
            "Berlin, relocation with sponsorship offered",
        ),
        (
            Onsite,
            "Berlin, Germany",
            &["DE"],
            Some(Limited),
            Maybe,
            "Berlin, relocation; sponsorship only in some cases",
        ),
        (
            Onsite,
            "Berlin, Germany",
            &["DE"],
            None,
            Unknown,
            "onsite in Berlin; doesn't say if it sponsors a visa",
        ),
        (
            Onsite,
            "Berlin, Germany",
            &["DE"],
            Some(NotOffered),
            No,
            "onsite in Berlin, no visa sponsorship",
        ),
        (
            Onsite,
            "Springfield",
            &[],
            Some(Offered),
            No,
            "onsite in Springfield",
        ),
    ];
    for &(workplace, city, countries, visa, kind, reason) in cases {
        let e = job(workplace, city, countries);
        let v = eligible_with_visa(&e, &viewer, visa);
        assert_eq!(
            (v.kind, v.reason.as_str()),
            (kind, reason),
            "{city} {visa:?}"
        );
    }

    let today = Viewer {
        country: "JP".into(),
        ..Viewer::default()
    };
    for &(workplace, city, countries, visa, ..) in cases {
        let v = eligible_with_visa(&job(workplace, city, countries), &today, visa);
        assert_eq!(v.kind, No, "off by default: {city} {visa:?} ({})", v.reason);
    }
}

#[test]
fn location_text_to_verdict() {
    use VerdictKind::*;
    let viewer = Viewer {
        country: "ID".into(),
        tz: Some(7.0),
        ..Viewer::default()
    };
    let cases: &[(&str, Option<bool>, VerdictKind)] = &[
        ("Indonesia; Malaysia", Some(true), Yes),
        ("Hong Kong; Singapore; Taiwan", Some(true), No),
        ("APAC", Some(true), Yes),
        ("Southeast Asia", Some(true), Yes),
        ("EMEA", Some(true), No),
        ("LATAM", Some(true), No),
        ("Europe; Indonesia", Some(true), Yes),
        ("Anywhere", Some(true), Yes),
        ("Remote", Some(true), Unknown),
        ("Hong Kong; Singapore; Taiwan", None, No),
        ("Indonesia; Malaysia; Philippines", None, Maybe),
        ("APAC; Hong Kong", None, Maybe),
        ("Berlin", None, No),
        ("Remote - Warsaw", Some(true), No),
        ("Jakarta", Some(true), Maybe),
        ("Remote, Colorado", Some(true), No),
        ("", None, Unknown),
        ("Singapore", Some(false), No),
        ("Idaho Falls, ID", None, No),
        ("Bandung, ID", None, Maybe),
    ];
    for &(text, remote, want) in cases {
        let e = eligibility_from_text(text, remote);
        let v = eligible_for(&e, &viewer);
        assert_eq!(
            v.kind, want,
            "{text:?} remote={remote:?}: {} ({e:?})",
            v.reason
        );
    }
}

#[test]
fn a_code_after_a_place_is_read_as_its_state_or_its_country() {
    let cases: &[(&str, &[&str])] = &[
        ("San Francisco, CA", &["US"]),
        ("Westminster, CO", &["US"]),
        ("Chicago, IL", &["US"]),
        ("Arlington, VA", &["US"]),
        ("Idaho Falls, ID", &["US"]),
        ("Indianapolis, IN", &["US"]),
        ("San Francisco, CA | New York City, NY", &["US"]),
        ("Austin, TX; Toronto, ON", &["CA", "US"]),
        ("Vancouver, BC", &["CA"]),
        ("London, ON", &["CA"]),
        ("Dublin, CA", &["US"]),
        ("Mumbai, MH", &["IN"]),
        ("Thane, MH, India", &["IN"]),
        ("Chennai, TN", &["IN"]),
        ("Perth, WA", &["AU"]),
        ("Campinas, SP", &["BR"]),
        ("Jakarta, ID", &["ID"]),
        ("Bandung, ID", &["ID"]),
        ("Berlin, DE", &["DE"]),
        ("Dublin, IE", &["IE"]),
        ("Islamabad, PK", &["PK"]),
        ("London, UK", &["GB"]),
        ("Toronto, CA", &["CA"]),
        ("Remote (US)", &["US"]),
        ("Remote, CA", &["CA"]),
        ("Europe, DE", &["DE"]),
    ];
    for &(text, want) in cases {
        let e = eligibility_from_text(text, None);
        assert_eq!(e.countries, want, "{text:?}: {e:?}");
    }
    let near_a_city = eligibility_from_text("New York, NY", Some(true));
    assert_eq!(
        near_a_city.evidence.as_deref(),
        Some("names a city, not where remote work may be done from")
    );
}
