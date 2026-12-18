"""Morning and Evening Prayer (BCP pp. 37-135) from the Online BCP source
(github.com/bcponline/BCP-Source, DailyOffice/mp1, mp2, ep1, ep2.html) →
`library/office/*.ewm` (Rite Two) and `library/office/rite1/*.ewm`.

    python3 office.py BCP-Source/DailyOffice ../../library/office

The text is cut from the pages, not retyped; each item says where it
starts and ends and who speaks. Also prints the BUILTIN entries for
src-tauri/src/library.rs.
"""
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(__file__))
from bcp2ewm import parse  # noqa: E402

SEASONS = [
    ("Advent", "advent"),
    ("Christmas", "christmas"),
    ("Epiphany", "epiphany"),
    ("Lent", "lent"),
    ("Holy Week", "holy-week"),
    ("Easter Season", "easter"),
    ("Trinity Sunday", "trinity"),
    ("All Saints", "saints"),
    ("Occasions of Thanksgiving", "thanksgiving"),
    ("At any Time", "any-time"),
]
SEASON_TITLES = {
    "advent": "Advent", "christmas": "Christmas", "epiphany": "Epiphany", "lent": "Lent",
    "holy-week": "Holy Week", "easter": "Easter", "trinity": "Trinity Sunday",
    "saints": "All Saints and other Major Saints' Days", "thanksgiving": "Occasions of Thanksgiving",
    "any-time": "At any Time",
}


# Fixes to the source pages before they are read: (page, old, new).
PAGE_FIXES = [
    # Six of the sentences stand outside any paragraph, and are lost.
    ("ep2.html", 'on page 117</p>\n\nLet my prayer', 'on page 117</p>\n\n<p>Let my prayer'),
]


class Page:
    def __init__(self, path):
        name = os.path.basename(path)
        fixes = [(o, n) for f, o, n in PAGE_FIXES if f == name]
        if fixes:
            src = open(path, encoding="utf-8", errors="replace").read()
            for old, new in fixes:
                if old not in src:
                    raise SystemExit(f"page fix not found in {name}: {old!r}")
                src = src.replace(old, new)
            with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False, encoding="utf-8") as f:
                f.write(src)
            path = f.name
        self.ev = parse(path)

    def text(self, i):
        e = self.ev[i]
        return e[2] if e[0] == "row" else e[1] if e[0] in ("p", "rubric") else ""

    def find(self, marker, start=0, kind=None):
        for i in range(start, len(self.ev)):
            e = self.ev[i]
            if kind and e[0] != kind:
                continue
            t = re.sub(r"\s+", " ", " ".join(str(x) for x in e[1:] if isinstance(x, str)))
            if marker in t:
                return i
        raise SystemExit(f"marker not found: {marker!r}")

    def page_of(self, i):
        return next((e[1] for e in self.ev[i:] if e[0] == "page"), None)


def tidy(s):
    s = s.replace("\u00a0", " ")
    s = re.sub(r"\s+", " ", s).strip()
    return s.replace(" ,", ",").replace("thyChurch", "thy Church").replace("holy,good", "holy, good")


def prose(t):
    """Wrapped lines → one line; italic marks and source citations dropped."""
    t = re.sub(r"_\[.*?\]_", "", t)
    return tidy(t.replace("\n", " ").replace("*", ""))


def verse(t):
    """Lines kept (canticles, creeds, prayers set as lines)."""
    return [tidy(l.replace("*", "").rstrip(" *")) for l in t.split("\n") if tidy(l.replace("*", ""))]


def rejoin(lines):
    """Lines the web page broke for width ("…desires of our" / "own hearts,")."""
    out = []
    for l in lines:
        if out and not out[-1].endswith((",", ";", ":", ".", "!", "?")) and len(l.split()) <= 3 and l[:1].islower():
            out[-1] += " " + l
        else:
            out.append(l)
    return out


def say(role, lines):
    if isinstance(lines, str):
        lines = [lines]
    bold = role in ("People", "All")
    fmt = (lambda l: f"**{l}**") if bold else (lambda l: l)
    return [f"[{role}] {fmt(lines[0])}"] + [f"    {fmt(l)}" for l in lines[1:]]


def rubric(t):
    return [f"[Rubric] *{prose(t)}*"]


def with_response(role, t):
    """'Text. *Amen.*' → the text, then the people's response."""
    t = re.sub(r"_\[.*?\]_", "", t)
    m = re.match(r"^(.*?)\s*\*([^*]+)\*\s*$", t.replace("\n", " ").strip(), re.S)
    if m and m.group(1).strip():
        return say(role, prose(m.group(1))) + say("People", prose(m.group(2)))
    return say(role, prose(t))


SLIDE = ["", "---", ""]


class Item:
    def __init__(self, name, title, typ, page, body, rite, full=False):
        self.name, self.title, self.typ, self.page, self.body, self.rite, self.full = name, title, typ, page, body, rite, full

    def render(self):
        fm = ["---", f"title: {self.title}", f"type: {self.typ}", f"citation: BCP {self.page}",
              f"rite: {'I' if self.rite == 1 else 'II'}"]
        if self.full:
            fm.append("bulletin: full")
        fm.append("---")
        return "\n".join(fm) + "\n\n" + "\n".join(self.body).strip() + "\n"


def sentences(pg, office, rite):
    """The opening sentences, by season (Morning Prayer) or all (Evening)."""
    stop = pg.find("Confession of Sin may then be said")
    chunks = []  # (season or None, text)
    season = None
    for i in range(1, stop):
        e = pg.ev[i]
        if e[0] != "p":
            continue
        t = e[1]
        m = re.match(r"^\*([^*]+)\*\s*\n?(.*)$", t, re.S)
        if m and any(m.group(1).strip().startswith(s) for s, _ in SEASONS):
            season = next(k for s, k in SEASONS if m.group(1).strip().startswith(s))
            # "*Easter Season, including …\nPentecost*": the heading may run on.
            t = m.group(2)
        elif re.match(r"^\*[^*]+\*$", t.strip()):
            continue
        chunks.append((season, t))
    by = {}
    for s, t in chunks:
        by.setdefault(s, []).append(t)
    out = {}
    for s, texts in by.items():
        joined = " ".join(x.replace("\n", " ") for x in texts)
        joined = re.sub(r"^Pentecost\*\s*", "", joined.strip())
        slides = []
        for m in re.finditer(r"(.+?)(?:_\[\s*(.+?)\s*\]_|$)", joined):
            body, ref = m.group(1).strip(), m.group(2)
            if not body:
                continue
            lines = []
            # "Alleluia! Christ is risen. *The Lord is risen indeed. Alleluia!* On this day …"
            parts = re.split(r"\*([^*]+)\*", body)
            for k, part in enumerate(parts):
                part = tidy(part)
                if not part:
                    continue
                if k % 2:
                    lines += say("People", part)
                else:
                    if lines:
                        slides.append(lines)
                        lines = []
                    lines += say("Officiant", part)
            if ref and lines:
                lines.append(f"[Rubric] *{tidy(ref)}*")
            if lines:
                slides.append(lines)
        out[s] = slides
    return out, pg.page_of(1)


def build(src, rite):
    r2 = rite == 2
    mp = Page(os.path.join(src, f"mp{rite}.html"))
    ep = Page(os.path.join(src, f"ep{rite}.html"))
    items = []

    def add(name, title, typ, page, body, full=False):
        items.append(Item(name, title, typ, page, body, rite, full))

    # ---- Opening sentences
    by, page = sentences(mp, "mp", rite)
    for _, key in SEASONS:
        slides = by.get(key)
        if not slides:
            raise SystemExit(f"no sentences for {key} (Rite {rite})")
        body = rubric("The Officiant begins the service with one or more of these sentences of Scripture.")
        for s in slides:
            body += SLIDE + s
        add(f"mp-sentences-{key}", f"Opening Sentences: {SEASON_TITLES[key]} (Morning Prayer)", "prayer", page, body)
    by, page = sentences(ep, "ep", rite)
    body = rubric("The Officiant begins the service with one or more of the following sentences of Scripture.")
    for s in [x for v in by.values() for x in v]:
        body += SLIDE + s
    add("ep-sentences", "Opening Sentences (Evening Prayer)", "prayer", page, body)

    # ---- Confession of Sin (the short bidding; the same at both Offices)
    i = mp.find("Let us confess our sins" if r2 else "Let us humbly confess our sins", kind="p")
    j = mp.find("The Priest alone stands and says", i)
    confession = []
    for k in range(i + 1, j):
        if mp.ev[k][0] == "p":
            confession += verse(mp.ev[k][1])
    absolution = mp.text(j + 1)
    body = (say("Officiant", prose(mp.text(i))) + rubric("Silence may be kept. Officiant and People together, all kneeling")
            + SLIDE + say("All", rejoin(confession)) + SLIDE + rubric("The Priest alone stands and says")
            + with_response("Priest", absolution)
            + rubric('A deacon or lay person using the preceding form remains kneeling, and substitutes "us" for "you" and "our" for "your."'))
    add("confession", "Confession of Sin (Daily Office)", "prayer", mp.page_of(i), body, full=True)

    # ---- The Invitatory: versicle, Gloria Patri (with Alleluia except in Lent)
    for office, pg, first in (("mp", mp, "open"), ("ep", ep, "make speed")):
        i = pg.find(first, kind="row")
        v, r = pg.ev[i][2], pg.ev[i + 1][2]
        g = pg.find("Glory to the Father", i, kind="p")
        gloria = [x.strip() + (":" if n == 0 else "") for n, x in enumerate(prose(pg.text(g)).split(":", 1))]
        base = rubric("All stand") + say("Officiant", tidy(v)) + say("People", tidy(r)) + SLIDE
        name = "Morning Prayer" if office == "mp" else "Evening Prayer"
        add(f"{office}-invitatory", f"The Invitatory ({name})", "prayer", pg.page_of(i),
            base + say("All", gloria + ["Alleluia."]), full=True)
        add(f"{office}-invitatory-lent", f"The Invitatory ({name}, Lent)", "prayer", pg.page_of(i),
            base + say("All", gloria), full=True)

    # ---- Venite, Jubilate, Christ our Passover (Morning Prayer)
    def canticle(name, title, start, end):
        i = mp.find(start, kind="p")
        j = mp.find(end, i + 1)
        verses = [mp.ev[k][1] for k in range(i + 1, j) if mp.ev[k][0] == "p"]
        body = []
        for n, v in enumerate(verses):
            if n:
                body += SLIDE
            body += say("All", verse(v))
        add(name, title, "prayer", mp.page_of(i), body, full=True)

    canticle("venite", "Venite (Psalm 95:1-7)", "Venite", "or Psalm 95")
    canticle("jubilate", "Jubilate (Psalm 100)", "Jubilate", "In Easter Week")
    canticle("pascha-nostrum", "Christ our Passover (Pascha nostrum)", "Christ our Passover", "Then follows")

    # ---- O Gracious Light (Evening Prayer)
    i = ep.find("O Gracious Light", kind="p")
    j = ep.find("Then follows", i + 1)
    body = []
    for n, k in enumerate(k for k in range(i + 1, j) if ep.ev[k][0] == "p"):
        if n:
            body += SLIDE
        body += say("All", verse(ep.ev[k][1]))
    add("phos-hilaron", "O Gracious Light (Phos hilaron)", "prayer", ep.page_of(i), body, full=True)

    # ---- The Apostles' Creed
    i = mp.find("The Apostles' Creed", kind="p")
    j = next(k for k in range(i + 1, len(mp.ev)) if mp.ev[k][0] == "h" or "may be used instead" in mp.text(k))
    lines = rejoin([l for k in range(i + 1, j) if mp.ev[k][0] == "p" and not mp.ev[k][1].startswith("*") for l in verse(mp.ev[k][1])])
    # Three slides: the Father, the Son, the Holy Spirit.
    a = next(n for n, l in enumerate(lines) if "Jesus Christ" in l)
    b = next(n for n, l in enumerate(lines) if l.startswith("I believe in the Holy") or l.startswith("I believe in the Holy Ghost"))
    body = (rubric("Officiant and People together, all standing") + say("All", lines[:a]) + SLIDE
            + say("All", lines[a:b]) + SLIDE + say("All", lines[b:]))
    add("apostles-creed", "The Apostles' Creed", "prayer", mp.page_of(i), body, full=True)

    # ---- The Prayers: salutation, the Lord's Prayer, Suffrages A
    for office, pg in (("mp", mp), ("ep", ep)):
        i = pg.find("The Lord be with you", kind="row")
        lp = pg.find("Our Father, who art in heaven")
        e = pg.ev[lp]
        lord = verse(e[1] if e[0] == "p" else e[1] + "\n" + e[2] if len(e) > 2 and isinstance(e[2], str) else e[1])
        # the page breaks the prayer; take the following lines up to the rubric
        k = lp + 1
        while k < len(pg.ev) and pg.ev[k][0] in ("p", "page") and "Suffrages" not in pg.text(k):
            if pg.ev[k][0] == "p":
                lord += verse(pg.ev[k][1])
            k += 1
        lord = lord[: next(n for n, l in enumerate(lord) if "Amen" in l) + 1]
        s = pg.find("V. ", lp)
        suff = []
        for k in range(s, len(pg.ev)):
            e = pg.ev[k]
            if e[0] == "page":
                continue
            if e[0] != "p" or not e[1].lstrip().startswith("V."):
                break
            suff += [tidy(l) for l in e[1].split("\n") if l.strip()]
        sbody = []
        for l in suff:
            l = l.replace("*", "")
            if l.startswith("V."):
                sbody += say("Officiant", tidy(l[2:]))
            elif l.startswith("R."):
                sbody += say("People", tidy(l[2:]))
            elif sbody:
                sbody.append("    " + (f"**{l}**" if sbody[-1].startswith(("[People]", "    **")) else l))
        half = next(n for n in range(len(sbody) // 2, len(sbody)) if sbody[n].startswith("[Officiant]"))
        body = (rubric("The People stand or kneel") + say("Officiant", tidy(pg.ev[i][2]))
                + say("People", tidy(pg.ev[i + 1][2])) + say("Officiant", tidy(pg.ev[i + 2][2])) + SLIDE
                + rubric("Officiant and People") + say("All", lord) + SLIDE + sbody[:half] + SLIDE + sbody[half:])
        name = "Morning Prayer" if office == "mp" else "Evening Prayer"
        add(f"{office}-prayers", f"The Prayers ({name})", "prayer", pg.page_of(i), body, full=True)

    # ---- The Collects
    collects = {
        "mp": [("sundays", "A Collect for Sundays"), ("fridays", "A Collect for Fridays"),
               ("saturdays", "A Collect for Saturdays"), ("renewal", "A Collect for the Renewal of Life"),
               ("peace", "A Collect for Peace"), ("grace", "A Collect for Grace"),
               ("guidance", "A Collect for Guidance")],
        "ep": [("sundays", "A Collect for Sundays"), ("fridays", "A Collect for Fridays"),
               ("saturdays", "A Collect for Saturdays"), ("peace", "A Collect for Peace"),
               ("perils", "A Collect for Aid against Perils"), ("protection", "A Collect for Protection"),
               ("presence", "A Collect for the Presence of Christ")],
    }
    for office, pg in (("mp", mp), ("ep", ep)):
        name = "Morning Prayer" if office == "mp" else "Evening Prayer"
        for key, heading in collects[office]:
            i = pg.find(heading, kind="p")
            k = next(k for k in range(i + 1, len(pg.ev)) if pg.ev[k][0] == "p")
            add(f"{office}-collect-{key}", f"{heading} ({name})", "collect", pg.page_of(i),
                ["# " + heading, ""] + with_response("Officiant", pg.ev[k][1]))
        # The first prayer for mission.
        i = pg.find("unless the Eucharist or a form of general intercession")
        k = next(k for k in range(i + 1, len(pg.ev)) if pg.ev[k][0] == "p")
        add(f"{office}-mission", f"A Prayer for Mission ({name})", "collect", pg.page_of(k),
            rubric("Then, unless the Eucharist or a form of general intercession is to follow, one of these prayers for mission is added.")
            + with_response("Officiant", pg.ev[k][1]))

    # ---- The General Thanksgiving, the Prayer of St. Chrysostom
    i = mp.find("The General Thanksgiving", kind="p")
    j = mp.find("Chrysostom", i + 1)
    lines = rejoin([l for k in range(i + 1, j) if mp.ev[k][0] == "p" and not mp.ev[k][1].startswith("*") for l in verse(mp.ev[k][1])])
    mid = next(n for n in range(len(lines) // 2, len(lines)) if lines[n - 1].endswith((";", ".", ":")))
    add("general-thanksgiving", "The General Thanksgiving", "prayer", mp.page_of(i),
        rubric("Officiant and People") + say("All", lines[:mid]) + SLIDE + say("All", lines[mid:]), full=True)
    i = mp.find("Chrysostom", kind="p")
    k = next(k for k in range(i + 1, len(mp.ev)) if mp.ev[k][0] == "p")
    add("chrysostom", "A Prayer of St. Chrysostom", "prayer", mp.page_of(i),
        ["# A Prayer of St. Chrysostom", ""] + with_response("Officiant", mp.ev[k][1]))

    # ---- The dismissal and the Grace
    i = mp.find("Let us bless the Lord", kind="p")
    g = mp.find("The grace of our Lord Jesus Christ", i, kind="p")
    grace = mp.ev[g][1]
    for key, alleluia in (("dismissal", ""), ("dismissal-easter", " Alleluia, alleluia.")):
        body = (say("Officiant", "Let us bless the Lord." + alleluia) + say("People", "Thanks be to God." + alleluia)
                + SLIDE + with_response("Officiant", grace))
        title = "Let us bless the Lord (Daily Office" + (", Easter Season)" if alleluia else ")")
        add(key, title, "prayer", mp.page_of(i), body)
    return items


def main():
    src, out = sys.argv[1], sys.argv[2]
    names = []
    for rite in (2, 1):
        d = out if rite == 2 else os.path.join(out, "rite1")
        os.makedirs(d, exist_ok=True)
        for it in build(src, rite):
            with open(os.path.join(d, it.name + ".ewm"), "w") as f:
                f.write(it.render())
            names.append(("office/" if rite == 2 else "office/rite1/") + it.name)
    for n in names:
        print(f'    "{n}",')


if __name__ == "__main__":
    main()
