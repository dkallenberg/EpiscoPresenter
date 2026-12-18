//! Daily Morning and Evening Prayer (BCP pp. 37-135): the order of the
//! Office, with its psalms, lessons and canticles from the Daily Office
//! Lectionary ([`episco_core::daily_office`]) already in place.
//!
//! The texts are the built-in items in `library/office/` (Rite Two) and
//! `library/office/rite1/` (Rite One), cut from the Prayer Book by
//! `tools/bcp/office.py`.

use episco_core::bcp::Rite;
use episco_core::calendar::{easter, liturgical_day, Date};
use episco_core::daily_office::{self, Office};
use episco_core::season::Season;
use episco_core::{Cue, CueOverrides, LiturgyDocument};

use crate::library::builtin_doc;
use crate::services::{hymn_cue, sermon_cue};

fn item(rite: Rite, name: &str) -> Option<Cue> {
    let path = match rite {
        Rite::Two => format!("office/{name}"),
        Rite::One => format!("office/rite1/{name}"),
    };
    builtin_doc(&path).map(doc_cue)
}

fn doc_cue(doc: LiturgyDocument) -> Cue {
    Cue::liturgy("", doc, None, CueOverrides::default())
}

/// The opening sentences for the date (Morning Prayer's are by season).
fn sentences_key(date: Date, holy_day: Option<&str>) -> &'static str {
    let day = liturgical_day(date);
    let to_easter = easter(date.year).days_until(date);
    if let Some(h) = holy_day {
        return match h {
            "Thanksgiving Day" | "Independence Day" => "thanksgiving",
            // The feasts of our Lord keep their season's sentences.
            h if ["Presentation", "Annunciation", "Transfiguration", "Holy Cross", "Holy Name"]
                .iter()
                .any(|w| h.contains(w)) =>
            {
                "any-time"
            }
            _ => "saints",
        };
    }
    if to_easter == 56 {
        return "trinity";
    }
    match day.season {
        // Christmas Eve is Advent until the evening.
        _ if date.month == 12 && date.day == 24 => "advent",
        Season::Advent => "advent",
        Season::Christmas => "christmas",
        Season::Epiphany if date.month == 1 && date.day <= 13 => "epiphany",
        Season::Lent => "lent",
        Season::HolyWeek => "holy-week",
        Season::Easter => "easter",
        // The Day of Pentecost is in Eastertide's sentences.
        Season::Pentecost if to_easter == 49 => "easter",
        _ => "any-time",
    }
}

/// The collect for the day of the week, or one of the others in turn.
fn weekday_collect(office: Office, date: Date) -> &'static str {
    match (office, date.weekday()) {
        (_, 0) => "sundays",
        (_, 5) => "fridays",
        (_, 6) => "saturdays",
        (Office::Morning, 1) => "renewal",
        (Office::Morning, 2) => "peace",
        (Office::Morning, 3) => "grace",
        (Office::Morning, _) => "guidance",
        (Office::Evening, 1) => "peace",
        (Office::Evening, 2) => "perils",
        (Office::Evening, 3) => "protection",
        (Office::Evening, _) => "presence",
    }
}

/// The whole Office for `date`, in order.
pub fn order(office: Office, rite: Rite, date: Date) -> Vec<Cue> {
    let p = daily_office::for_office(date, office);
    let day = liturgical_day(date);
    let to_easter = easter(date.year).days_until(date);
    let lent = matches!(day.season, Season::Lent | Season::HolyWeek);
    let easter_season = (0..=49).contains(&to_easter);
    let o = match office {
        Office::Morning => "mp",
        Office::Evening => "ep",
    };
    let sentences = match office {
        Office::Morning => format!("mp-sentences-{}", sentences_key(date, p.holy_day.as_deref())),
        Office::Evening => "ep-sentences".to_string(),
    };
    let mut v: Vec<Option<Cue>> = vec![
        hymn_cue("Opening Hymn"),
        item(rite, &sentences),
        item(rite, "confession"),
        item(rite, &format!("{o}-invitatory{}", if lent { "-lent" } else { "" })),
    ];
    // The Invitatory Psalm (Christ our Passover in Easter Week), or O Gracious Light.
    v.push(match office {
        Office::Morning if (0..7).contains(&to_easter) => item(rite, "pascha-nostrum"),
        Office::Morning => item(rite, "venite"),
        Office::Evening => item(rite, "phos-hilaron"),
    });
    // The Psalms, the Lessons and their Canticles.
    v.extend(daily_office::documents(&p, rite).into_iter().map(|(_, doc)| Some(doc_cue(doc))));
    // A sermon on Sundays and holy days (BCP p. 142: after the Lessons).
    if date.is_sunday() || p.holy_day.is_some() {
        v.push(Some(sermon_cue()));
    }
    v.extend([
        item(rite, "apostles-creed"),
        item(rite, &format!("{o}-prayers")),
        daily_office::collect(&p, rite).map(doc_cue),
        item(rite, &format!("{o}-collect-{}", weekday_collect(office, date))),
        item(rite, &format!("{o}-mission")),
        hymn_cue("Hymn or Anthem"),
        item(rite, "general-thanksgiving"),
        item(rite, "chrysostom"),
        item(rite, if easter_season { "dismissal-easter" } else { "dismissal" }),
    ]);
    v.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(cues: &[Cue]) -> Vec<String> {
        cues.iter().filter_map(|c| c.document().map(|d| d.meta.title.clone())).collect()
    }

    #[test]
    fn every_item_is_built_in() {
        for rite in [Rite::Two, Rite::One] {
            for date in
                ["2026-12-08", "2026-12-13", "2027-02-12", "2027-03-28", "2027-03-30", "2027-05-23", "2027-06-05"]
            {
                let date: Date = date.parse().unwrap();
                for office in [Office::Morning, Office::Evening] {
                    let cues = order(office, rite, date);
                    // Hymn, sentences, confession, invitatory, Venite/Phos, psalm,
                    // lesson, canticle, lesson, canticle, creed, prayers, collect of
                    // the day, collect, mission, hymn, thanksgiving, Chrysostom,
                    // dismissal: at least 19.
                    assert!(cues.len() >= 19, "{date} {office:?} {rite:?}: {:?}", titles(&cues));
                }
            }
        }
    }

    #[test]
    fn morning_prayer_in_advent() {
        let date: Date = "2026-12-08".parse().unwrap(); // Tuesday of 2 Advent, Year One
        let t = titles(&order(Office::Morning, Rite::Two, date));
        assert_eq!(t[1], "Opening Sentences: Advent (Morning Prayer)");
        assert_eq!(t[3], "The Invitatory (Morning Prayer)");
        assert_eq!(t[4], "Venite (Psalm 95:1-7)");
        assert!(t.iter().any(|x| x == "First Lesson"));
        assert!(t.iter().any(|x| x.starts_with("Canticle 13")), "Tuesday: Benedictus es");
        assert!(t.iter().any(|x| x == "Collect of the Day"));
        assert!(t.iter().any(|x| x == "A Collect for Peace (Morning Prayer)"));
        assert_eq!(t.last().unwrap(), "Let us bless the Lord (Daily Office)");
        assert!(!t.iter().any(|x| x == "The Sermon"), "no sermon on a weekday");
    }

    #[test]
    fn evening_prayer_in_lent_and_easter() {
        let lent: Date = "2027-02-21".parse().unwrap(); // the First Sunday in Lent
        let t = titles(&order(Office::Evening, Rite::One, lent));
        assert_eq!(t[3], "The Invitatory (Evening Prayer, Lent)");
        assert_eq!(t[4], "O Gracious Light (Phos hilaron)");
        assert!(t.iter().any(|x| x == "The Sermon"));
        assert!(t.iter().any(|x| x.starts_with("Canticle 3")), "the Magnificat, traditional: {t:?}");
        let easter: Date = "2027-03-30".parse().unwrap();
        let t = titles(&order(Office::Morning, Rite::Two, easter));
        assert_eq!(t[4], "Christ our Passover (Pascha nostrum)");
        assert_eq!(t.last().unwrap(), "Let us bless the Lord (Daily Office, Easter Season)");
    }

    #[test]
    fn a_service_of_evening_prayer() {
        use crate::occasions::{Occasion, Options};
        use crate::services::{build_for_test, ServiceOptions};
        let opts = ServiceOptions {
            occasion: Options { occasion: Occasion::EveningPrayer, bishop: true, ..Default::default() },
            ..Default::default()
        };
        let s = build_for_test("2026-12-24".parse().unwrap(), opts);
        let mp = titles(&order(Office::Morning, Rite::Two, "2026-12-24".parse().unwrap()));
        assert_eq!(mp[1], "Opening Sentences: Advent (Morning Prayer)");
        assert_eq!(s.title, "Evening Prayer");
        assert_eq!(s.liturgy.as_deref(), Some("Evening Prayer"));
        let t = titles(&s.cues);
        // Christmas Eve: the Eve of the Nativity, with Christmas Day's collect.
        assert!(t.iter().any(|x| x == "Collect of the Day"));
        assert!(t.iter().any(|x| x == "First Lesson"));
        assert!(!t.iter().any(|x| x.contains("Blessing")), "{t:?}");
        assert!(!t.iter().any(|x| x == "The Gospel"), "no Eucharistic propers: {t:?}");
    }
}
