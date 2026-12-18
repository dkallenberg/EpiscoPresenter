"""The Daily Office Lectionary (BCP pp. 934-1001) from the Online BCP source
(github.com/bcponline/BCP-Source, folder DOLectionary/) → the plain-text
table `library/lectionary/daily-office.txt`.

    python3 dolectionary.py BCP-Source/DOLectionary > ../../library/lectionary/daily-office.txt

Each page of the book is a table followed by a footer naming its year
("Daily Office Year One"); a day is a row of psalms (morning ‖ evening)
and a row of readings. Markers: ** morning only, *** evening only.
"""
import html
import os
import re
import sys

SEASONS = ["Advent", "Christmas", "Epiphany", "Lent", "Easter", "Pentecost"]

ABBR = {
    "1 Cor": "1 Corinthians", "1 Macc": "1 Maccabees", "1 Pet": "1 Peter", "1 Sam": "1 Samuel",
    "1 Thess": "1 Thessalonians", "1 Tim": "1 Timothy", "2 Chron": "2 Chronicles", "2 Cor": "2 Corinthians",
    "2 Pet": "2 Peter", "2 Thess": "2 Thessalonians", "2 Tim": "2 Timothy", "2 tim": "2 Timothy",
    "ACts": "Acts", "Col": "Colossians", "Dan": "Daniel", "Deut": "Deuteronomy", "Eccles": "Ecclesiastes",
    "Ecclus": "Ecclesiasticus", "Eph": "Ephesians", "Exod": "Exodus", "Ezek": "Ezekiel", "Gal": "Galatians",
    "Gen": "Genesis", "Hab": "Habakkuk", "Heb": "Hebrews", "Isa": "Isaiah", "Jer": "Jeremiah",
    "Lam": "Lamentations", "Lev": "Leviticus", "Mal": "Malachi", "Mat": "Matthew", "Matt": "Matthew",
    "Neh": "Nehemiah", "Num": "Numbers", "Phil": "Philippians", "Prov": "Proverbs", "Rev": "Revelation",
    "Rom": "Romans", "Zech": "Zechariah", "Zeph": "Zephaniah",
}

# Typing errors in the source, checked against the printed book.
FIXES = {
    "Heb, 1:1-12": "Heb. 1:1-12",
    "Matt. 12-14-21": "Matt. 12:14-21",
    "2 John -13": "2 John 1-13",
    "Col. (3:18--4:1)2-18": "Col. (3:18--4:1) 4:2-18",
}
PSALM_FIXES = {"10-11": "10, 11", "42. 43": "42, 43", "20 21:1-7(8-14)": "20, 21:1-7(8-14)"}

DAY_LABELS = {"Jan 8.": "Jan. 8", "Dec 24": "Dec. 24"}


def clean(c):
    c = re.sub(r'<span style="font-family: Wingdings">v</span>', " ‖ ", c)
    c = re.sub(r"<br\s*/?>", " ", c)
    c = re.sub(r"<[^>]+>", "", c)
    c = re.sub(r"(&nbsp;){3,}", " | ", c)
    c = html.unescape(c).replace("\xa0", " ")
    c = re.sub(r"\s+", " ", c).strip()
    return re.sub(r"(\| )+\|", "|", c)


def pages(path):
    s = open(path, encoding="utf-8", errors="replace").read()
    for m in re.finditer(r'<table class="lecttable">(.*?)</table>(.*?)(?=<table class="lecttable">|$)', s, re.S):
        year = "One" if "Year One" in m.group(2) else "Two"
        rows = []
        for tr in re.findall(r"<tr[^>]*>(.*?)</tr>", m.group(1), re.S):
            tds = [clean(c) for c in re.findall(r"<td[^>]*>(.*?)</td>", tr, re.S)]
            if any(tds):
                rows.append(tds)
        yield year, rows


def book(cite):
    """'Isa. 1:1-9' → 'Isaiah 1:1-9'; '--' → em dash."""
    cite = cite.strip()
    for old, new in FIXES.items():
        cite = cite.replace(old, new)
    m = re.match(r"^((?:[123] )?[A-Za-z]+)\.?\s+(.*)$", cite)
    if m and m.group(1) in ABBR:
        cite = ABBR[m.group(1)] + " " + m.group(2)
    # Optional verses in brackets, as in the Eucharistic lectionary.
    return cite.replace("--", "—").replace("(", "[").replace(")", "]")


def psalms(p):
    p = p.strip()
    if not p or set(p) <= set("-"):
        return "-"
    p = re.sub(r"^95\*\s*&?\s*", "", p)  # "95* & 22": Psalm 95 as the Invitatory
    p = PSALM_FIXES.get(p, p)
    p = p.replace("*", "").replace(" ,", ",").replace(", or ", " or ")
    return re.sub(r",(?=\S)", ", ", p).strip()


def readings(text, out):
    """Adds a readings row to `out`: [(citation, alternatives, office)]."""
    for part in text.strip(" |").split(" | "):
        part = part.strip().strip("<").strip()
        if not part or set(part) <= set("-"):
            continue
        office = "evening" if part.endswith("***") else "morning" if part.endswith("**") else None
        part = part.rstrip("*").strip()
        alt = part.startswith("or ")
        part = part[3:] if alt else part
        # "Luke 24:13-35, or John 20:19-23"
        choices = [book(x) for x in re.split(r",? or ", part)]
        # "John 11:1-27 or 12:1-10": the alternative takes the book of the first.
        name = re.match(r"^((?:[123] )?[A-Za-z]+(?: of [A-Za-z]+)?) ", choices[0])
        choices = [c if not c[:1].isdigit() or re.match(r"^[123] [A-Z]", c) else f"{name.group(1)} {c}"
                   for c in choices] if name else choices
        if alt and out:
            # "or Gen. 22:1-14" on a line of its own: the first reading's alternative
            out[0][1].extend(choices)
        else:
            out.append((choices[0], choices[1:], office))


def fmt(r):
    cite, alts, office = r
    s = cite + (f" (or {'; or '.join(alts)})" if alts else "")
    return s + (f" ({office})" if office else "")


def week_name(h):
    m = re.match(r"^Proper (\d+)", h)
    if m:
        return f"Proper {m.group(1)}"
    h = h.replace("Week of ", "")
    return {"Christmas Day and Following": "Christmas", "The Epiphany and Following": "Epiphany"}.get(h, h)


def is_heading(t):
    return t.startswith(("Week of", "Proper", "Holy Week", "Easter Week", "Christmas Day and", "The Epiphany and"))


def season(path):
    for year, rows in pages(path):
        yield f"[Year {year}]"
        i = 0
        while i < len(rows):
            r = rows[i]
            label = r[0].strip().strip("`").strip().rstrip("*")
            label = DAY_LABELS.get(label, label)
            text = r[1] if len(r) > 1 else ""
            if not label and is_heading(text):
                yield f"== {week_name(text)}"
                i += 1
                continue
            if label and "‖" in text and not label.startswith("*"):
                mp, ep = text.split("‖")
                rs = []
                i += 1
                while i < len(rows) and rows[i][0].strip() in ("", "`") and "‖" not in rows[i][1] \
                        and re.search(r"\d", rows[i][1]) and not is_heading(rows[i][1]) \
                        and not rows[i][1].startswith(("*", "On the", "the numbered", "most closely")):
                    readings(rows[i][1], rs)
                    i += 1
                yield " | ".join([label, psalms(mp.strip(" |")), psalms(ep.strip(" |"))] + [fmt(x) for x in rs])
                continue
            i += 1


# The Holy Days (BCP pp. 996-1000) are the same in both years: written out
# here from the source's run-together cells (Holy Days.html), and checked
# against the book. Eves are Evening Prayer on the day before.
HOLY_DAYS = """\
Saint Andrew (November 30) | 34 | 96, 100 | Isaiah 49:1-6 (morning) | 1 Corinthians 4:1-16 (morning) | Isaiah 55:1-5 (evening) | John 1:35-42 (evening)
Saint Thomas (December 21) | 23, 121 | 27 | Job 42:1-6 (morning) | 1 Peter 1:3-9 (morning) | Isaiah 43:8-13 (evening) | John 14:1-7 (evening)
Saint Stephen (December 26) | 28, 30 | 118 | 2 Chronicles 24:17-22 (morning) | Acts 6:1-7 (morning) | Wisdom 4:7-15 (evening) | Acts 7:59—8:8 (evening)
Saint John (December 27) | 97, 98 | 145 | Proverbs 8:22-30 (morning) | John 13:20-35 (morning) | Isaiah 44:1-8 (evening) | 1 John 5:1-12 (evening)
The Holy Innocents (December 28) | 2, 26 | 19, 126 | Isaiah 49:13-23 (morning) | Matthew 18:1-14 (morning) | Isaiah 54:1-13 (evening) | Mark 10:13-16 (evening)
The Confession of Saint Peter (January 18) | 66, 67 | 118 | Ezekiel 3:4-11 (morning) | Acts 10:34-44 (morning) | Ezekiel 34:11-16 (evening) | John 21:15-22 (evening)
The Conversion of Saint Paul (January 25) | 19 | 119:89-112 | Isaiah 45:18-25 (morning) | Philippians 3:4b-11 (morning) | Ecclesiasticus 39:1-10 (evening) | Acts 9:1-22 (evening)
Eve of the Presentation (February 1) | - | 113, 122 | 1 Samuel 1:20-28a | Romans 8:14-21
The Presentation (February 2) | 42, 43 | 48, 87 | 1 Samuel 2:1-10 (morning) | John 8:31-36 (morning) | Haggai 2:1-9 (evening) | 1 John 3:1-8 (evening)
Saint Matthias (February 24) | 80 | 33 | 1 Samuel 16:1-13 (morning) | 1 John 2:18-25 (morning) | 1 Samuel 12:1-5 (evening) | Acts 20:17-35 (evening)
Saint Joseph (March 19) | 132 | 34 | Isaiah 63:7-16 (morning) | Matthew 1:18-25 (morning) | 2 Chronicles 6:12-17 (evening) | Ephesians 3:14-21 (evening)
Eve of the Annunciation (March 24) | - | 8, 138 | Genesis 3:1-15 | Romans 5:12-21 (or Galatians 4:1-7)
The Annunciation (March 25) | 85, 87 | 110:1-5(6-7), 132 | Isaiah 52:7-12 (morning) | Hebrews 2:5-10 (morning) | Wisdom 9:1-12 (evening) | John 1:9-14 (evening)
Saint Mark (April 25) | 145 | 67, 96 | Ecclesiasticus 2:1-11 (morning) | Acts 12:25—13:3 (morning) | Isaiah 62:6-12 (evening) | 2 Timothy 4:1-11 (evening)
Saint Philip and Saint James (May 1) | 119:137-160 | 139 | Job 23:1-12 (morning) | John 1:43-51 (morning) | Proverbs 4:7-18 (evening) | John 12:20-26 (evening)
Eve of the Visitation (May 30) | - | 132 | Isaiah 11:1-10 | Hebrews 2:11-18
The Visitation (May 31) | 72 | 146, 147 | 1 Samuel 1:1-20 (morning) | Hebrews 3:1-6 (morning) | Zechariah 2:10-13 (evening) | John 3:25-30 (evening)
Saint Barnabas (June 11) | 15, 67 | 19, 146 | Ecclesiasticus 31:3-11 (morning) | Acts 4:32-37 (morning) | Job 29:1-16 (evening) | Acts 9:26-31 (evening)
Eve of Saint John the Baptist (June 23) | - | 103 | Ecclesiasticus 48:1-11 | Luke 1:5-23
The Nativity of Saint John the Baptist (June 24) | 82, 98 | 80 | Malachi 3:1-5 (morning) | John 3:22-30 (morning) | Malachi 4:1-6 (evening) | Matthew 11:2-19 (evening)
Saint Peter and Saint Paul (June 29) | 66 | 97, 138 | Ezekiel 2:1-7 (morning) | Acts 11:1-18 (morning) | Isaiah 49:1-6 (evening) | Galatians 2:1-9 (evening)
Independence Day (July 4) | 33 | 107:1-32 | Ecclesiasticus 10:1-8, 12-18 (morning) | James 5:7-10 (morning) | Micah 4:1-5 (evening) | Revelation 21:1-7 (evening)
Saint Mary Magdalene (July 22) | 116 | 30, 149 | Zephaniah 3:14-20 (morning) | Mark 15:47—16:7 (morning) | Exodus 15:19-21 (evening) | 2 Corinthians 1:3-7 (evening)
Saint James (July 25) | 34 | 33 | Jeremiah 16:14-21 (morning) | Mark 1:14-20 (morning) | Jeremiah 26:1-15 (evening) | Matthew 10:16-32 (evening)
Eve of the Transfiguration (August 5) | - | 84 | 1 Kings 19:1-12 | 2 Corinthians 3:1-9, 18
The Transfiguration (August 6) | 2, 24 | 72 | Exodus 24:12-18 (morning) | 2 Corinthians 4:1-6 (morning) | Daniel 7:9-10, 13-14 (evening) | John 12:27-36a (evening)
Saint Mary the Virgin (August 15) | 113, 115 | 45 or 138, 149 | 1 Samuel 2:1-10 (morning) | John 2:1-12 (morning) | Jeremiah 31:1-14 (or Zechariah 2:10-13) (evening) | John 19:23-27 (or Acts 1:6-14) (evening)
Saint Bartholomew (August 24) | 86 | 15, 67 | Genesis 28:10-17 (morning) | John 1:43-51 (morning) | Isaiah 66:1-2, 18-23 (evening) | 1 Peter 5:1-11 (evening)
Eve of Holy Cross (September 13) | - | 46, 87 | 1 Kings 8:22-30 | Ephesians 2:11-22
Holy Cross Day (September 14) | 66 | 118 | Numbers 21:4-9 (morning) | John 3:11-17 (morning) | Genesis 3:1-15 (evening) | 1 Peter 3:17-22 (evening)
Saint Matthew (September 21) | 119:41-64 | 19, 112 | Isaiah 8:11-20 (morning) | Romans 10:1-15 (morning) | Job 28:12-28 (evening) | Matthew 13:44-52 (evening)
Saint Michael and All Angels (September 29) | 8, 148 | 34, 150 or 104 | Job 38:1-7 (morning) | Hebrews 1:1-14 (morning) | Daniel 12:1-3 (or 2 Kings 6:8-17) (evening) | Mark 13:21-27 (or Revelation 5:1-14) (evening)
Saint Luke (October 18) | 103 | 67, 96 | Ezekiel 47:1-12 (morning) | Luke 1:1-4 (morning) | Isaiah 52:7-10 (evening) | Acts 1:1-8 (evening)
Saint James of Jerusalem (October 23) | 119:145-168 | 122, 125 | Jeremiah 11:18-23 (morning) | Matthew 10:16-22 (morning) | Isaiah 65:17-25 (evening) | Hebrews 12:12-24 (evening)
Saint Simon and Saint Jude (October 28) | 66 | 116, 117 | Isaiah 28:9-16 (morning) | Ephesians 4:1-16 (morning) | Isaiah 4:2-6 (evening) | John 14:15-31 (evening)
Eve of All Saints (October 31) | - | 34 | Wisdom 3:1-9 | Revelation 19:1, 4-10
All Saints' Day (November 1) | 111, 112 | 148, 150 | 2 Esdras 2:42-47 (morning) | Hebrews 11:32—12:2 (morning) | Wisdom 5:1-5, 14-16 (evening) | Revelation 21:1-4, 22—22:5 (evening)
Thanksgiving Day | 147 | 145 | Deuteronomy 26:1-11 (morning) | John 6:26-35 (morning) | Joel 2:21-27 (evening) | 1 Thessalonians 5:12-24 (evening)
"""

HEADER = """\
# The Daily Office Lectionary of the 1979 Book of Common Prayer (pp. 934-1001),
# public domain, from the Online BCP source (github.com/bcponline/BCP-Source)
# by tools/bcp/dolectionary.py. Do not edit by hand: change the script.
#
# [Year One] / [Year Two]: Year One begins on the First Sunday of Advent
# before an odd-numbered year. "== Week" starts a week ("1 Advent",
# "Christmas", "Epiphany", "Last Epiphany", "Holy Week", "Easter Week",
# "Proper 4"). [Holy Days] are the same in both years.
#
# day | morning psalms | evening psalms | readings…
# Readings are the Old Testament, the Epistle and the Gospel, unless marked
# "(morning)" or "(evening)" for one office. "(or …)": alternatives.
# Bracketed psalms may be left out; "-": none.
"""


def main():
    src = sys.argv[1]
    out = [HEADER]
    for s in SEASONS:
        out.append(f"\n# ---- {s}\n")
        out.extend(season(os.path.join(src, s + ".html")))
    out.append("\n[Holy Days]\n")
    out.append(HOLY_DAYS)
    print("\n".join(out))


if __name__ == "__main__":
    main()
