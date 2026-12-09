//! The Prayers of the People with places for names: with no names, each
//! form reads exactly as the Prayer Book text did before the places were
//! added (`tests/fixtures/prayers-bcp/`); with names, they are read in.

use episco_core::names::{self, Names};
use episco_core::{ewm, Block, LiturgyDocument};

const FORMS: [(&str, &str); 7] = [
    ("prayers-of-the-people-1.ewm", "prayers-of-the-people-1.ewm"),
    ("prayers-of-the-people-2.ewm", "prayers-of-the-people-2.ewm"),
    ("prayers-of-the-people-3.ewm", "prayers-of-the-people-3.ewm"),
    ("prayers-of-the-people-4.ewm", "prayers-of-the-people-4.ewm"),
    ("prayers-of-the-people-5.ewm", "prayers-of-the-people-5.ewm"),
    ("prayers-of-the-people-6.ewm", "prayers-of-the-people-6.ewm"),
    ("rite1/prayers-of-the-people.ewm", "rite1-prayers-of-the-people.ewm"),
];

fn read(path: &str) -> LiturgyDocument {
    let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    ewm::load_file(&path).unwrap_or_else(|e| panic!("{path}: {e}")).document
}

fn library(name: &str) -> LiturgyDocument {
    read(&format!("../../library/{name}"))
}

/// The text before places were added. Two petitions (Form V's community,
/// Rite I's government) had a line break inside "[especially *N.*]", left
/// from the page; the place keeps the bracket on one line.
fn before(name: &str) -> LiturgyDocument {
    let mut doc = read(&format!("tests/fixtures/prayers-bcp/{name}"));
    for block in &mut doc.blocks {
        if let Block::Paragraph { lines, .. } = block {
            let mut i = 1;
            while i < lines.len() {
                if ewm::write_inline(&lines[i - 1]).ends_with("[especially") {
                    let next = lines.remove(i);
                    let mut joined = ewm::write_inline(&lines[i - 1]);
                    joined.push(' ');
                    joined.push_str(ewm::write_inline(&next).trim_start_matches('\t'));
                    lines[i - 1] = ewm::parse_inline(&joined);
                } else {
                    i += 1;
                }
            }
        }
    }
    doc
}

fn text(doc: &LiturgyDocument) -> String {
    doc.blocks.iter().map(|b| b.plain_text()).collect::<Vec<_>>().join("\n")
}

fn every_name() -> Names {
    let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // As a service has them: standing names with their titles.
    [
        ("archbishop", n(&["Justin, Archbishop of Canterbury"])),
        ("presiding_bishop", n(&["Michael, our Presiding Bishop"])),
        ("bishop", n(&["Douglas, our Bishop"])),
        ("clergy", n(&["Fr. Thomas, Rector", "Mtr. Sarah, Assistant Priest"])),
        ("leaders", n(&["Joe, our President"])),
        ("community", n(&["Riverton"])),
        ("sick", n(&["Mary", "Robert", "the Williams family"])),
        ("departed", n(&["James"])),
        ("thanksgivings", n(&["the birth of Lucas"])),
        ("saints", n(&["Francis"])),
    ]
    .into_iter()
    .map(|(g, v)| (g.to_string(), v))
    .collect()
}

#[test]
fn with_no_names_every_form_is_the_prayer_book_text() {
    for (lib, fixture) in FORMS {
        let (woven, was) = (names::weave(&library(lib), &Names::new()), before(fixture));
        assert_eq!(woven.meta, was.meta, "{lib}");
        assert_eq!(woven.blocks.len(), was.blocks.len(), "{lib}");
        for (a, b) in woven.blocks.iter().zip(&was.blocks) {
            assert_eq!(a, b, "{lib}");
        }
    }
}

#[test]
fn every_form_has_places_for_names() {
    for (lib, _) in FORMS {
        let doc = library(lib);
        let groups = names::groups_in(&doc);
        assert!(groups.contains(&"departed") || groups.contains(&"sick"), "{lib}: {groups:?}");
        assert!(groups.iter().all(|g| names::is_group(g)), "{lib}");
        // The file writes back as it was read.
        assert_eq!(ewm::parse(&ewm::to_string(&doc)).unwrap().document, doc, "{lib}");
    }
}

#[test]
fn every_place_reads_its_names() {
    let names = every_name();
    for (lib, _) in FORMS {
        let woven = names::weave(&library(lib), &names);
        let t = text(&woven);
        assert!(!names::has_places(&woven), "{lib}");
        assert!(!t.contains("{{") && !t.contains("  "), "{lib}: {t}");
        for group in names::groups_in(&library(lib)) {
            let first = &names[group][0];
            let first = first.split(',').next().unwrap();
            assert!(t.contains(first), "{lib}: {group} ({first}) missing in\n{t}");
        }
    }
}

#[test]
fn petitions_read_aloud() {
    let names = every_name();
    let t = |lib: &str| text(&names::weave(&library(lib), &names));
    let iii = t("prayers-of-the-people-3.ewm");
    assert!(iii.contains("We pray for all bishops, priests, and deacons, especially Justin, Archbishop of Canterbury; Michael, our Presiding Bishop; Douglas, our Bishop; Fr. Thomas, Rector; and Mtr. Sarah, Assistant Priest;"), "{iii}");
    assert!(iii.contains("from any grief or trouble, especially Mary, Robert, and the Williams family;"), "{iii}");
    assert!(iii.contains("Give to the departed eternal rest, especially James."), "{iii}");
    assert!(iii.contains("We give thanks for the birth of Lucas. Let us pray for our own needs"), "{iii}");
    let ii = t("prayers-of-the-people-2.ewm");
    assert!(ii.contains("for the departed, especially James. Pray"), "{ii}");
    assert!(ii.contains("throughout the world; for Justin, Archbishop of Canterbury; Michael, our Presiding Bishop; and Douglas, our Bishop; for Fr. Thomas, Rector; and Mtr. Sarah, Assistant Priest; for this gathering"), "{ii}");
    let iv = t("prayers-of-the-people-4.ewm");
    assert!(iv.contains("serve the common good. We pray for Joe, our President."), "{iv}");
    assert!(ii.contains("I ask your prayers for Mary, Robert, and the Williams family."), "{ii}");
    let v = t("prayers-of-the-people-5.ewm");
    assert!(v.contains("For Justin, Archbishop of Canterbury; Michael, our Presiding Bishop; and Douglas, our Bishop, for all bishops and other ministers, especially Fr. Thomas, Rector; and Mtr. Sarah, Assistant Priest, and for all the holy people of God"), "{v}");
    let vi = t("prayers-of-the-people-6.ewm");
    assert!(vi.contains("We pray for all who have died, especially James, that they may"), "{vi}");
    let i = t("prayers-of-the-people-1.ewm");
    // Form I, as the parish reads it.
    assert!(i.contains("For Justin, Archbishop of Canterbury; Michael, our Presiding Bishop; and Douglas, our Bishop, for Fr. Thomas, Rector; and Mtr. Sarah, Assistant Priest, and for all the clergy and people, let us pray to the Lord."), "{i}");
    assert!(
        i.contains(
            "For Riverton, for every city and community, and for those who live in them, let us pray to the Lord."
        ),
        "{i}"
    );
    assert!(v.contains("For all who live and work in Riverton, we pray to you, O Lord."), "{v}");
    assert!(vi.contains("For Riverton, the nation, and the world;"), "{vi}");
    let r1 = t("rite1/prayers-of-the-people.ewm");
    assert!(r1.contains("to comfort and succor Mary, Robert, and the Williams family, and all those"), "{r1}");
}

#[test]
#[ignore = "prints every form with names, to read by eye"]
fn print_every_form() {
    for (lib, _) in FORMS {
        println!("==== {lib}\n{}\n", text(&names::weave(&library(lib), &every_name())));
    }
}

/// A parish copy has its places as markers ([, especially {Sick}]); read
/// back, it reads every name as the Planner's form does.
#[test]
fn a_copy_with_markers_reads_the_names_the_same() {
    for (lib, _) in FORMS {
        let doc = library(lib);
        let copy = names::markers_to_places(&names::places_to_markers(&doc));
        assert_eq!(text(&names::weave(&copy, &every_name())), text(&names::weave(&doc, &every_name())), "{lib}");
        if std::env::var_os("SHOW_MARKERS").is_some() {
            println!(
                "==== {lib}\n{}\n---- no names\n{}\n",
                text(&names::places_to_markers(&doc)),
                text(&names::weave(&copy, &Names::new()))
            );
        }
    }
}
