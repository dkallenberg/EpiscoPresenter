# Services, scheduling and autosave

## The Services screen

When the app opens, it shows **Services**. Open it again any time with
**☰ Services** in the top bar.

* **Upcoming** lists scheduled services by date. Each row shows the day's name
  in the church year, its lectionary year and Proper, its season colour and how
  many items it has. **Readings needed** means no reading or Gospel has been
  added yet. Click a row to open that service, or hover it and click ✕ to
  delete it.
* **Past services** are folded away below.
* **Schedule services…** opens one window with two choices (it opens on the
  one used last):
  * **One service**: a service for a date and time, of any kind (the
    Eucharist, Holy Week, an ordination, an event). **Time** offers the
    parish's regular services (below), which bring their rite, music and
    bulletin paper, or **Other…** for any time. Its **Music** and
    **Bulletin paper** can be changed for this service. The title fills in
    from the church year (for example, *The Twenty-Fifth Sunday after
    Pentecost*); you can change it. **Create & open**.
  * **Regular services**: each of the parish's regular services that is
    ticked, for the next 1–8 weeks (4 by default), where there is not one
    yet, each with its own rite, music and paper. **Schedule**. With no
    regular services set, one service is made each Sunday.

  The settings both share (whether a deacon is serving, what to start from,
  readings, Bible; for one service the rite, Prayers of the People and
  Eucharistic Prayer) appear once. For regular services the Prayers and
  Eucharistic Prayer are those last chosen for each one's rite.
* **Open file…** opens a service plan from anywhere, and **Example** loads the
  built-in example.

### Regular services

**⚙ Settings → Parish details → Services** lists the parish's regular
services. Each has:

| Setting | |
| --- | --- |
| **Day** and **Time** | Sunday at 8:00, Wednesday at 12:10, … |
| **Name** | Optional: *Early service* |
| **Rite** | Rite I or Rite II |
| **Bulletin paper** | The parish's, or its own (an 8:00 bulletin on a letter sheet) |
| **Music** | The places it has music: Prelude, Entrance Hymn, Hymn of Praise (the Gloria sung), Gradual, Sequence, Offertory Anthem, Offertory Hymn, Communion Hymn, Closing Hymn, Postlude; or **No music** |

A new service follows its music: hymn places it does not use are left out,
a Gradual and a Sequence hymn go before the Gospel (in that order), the
Offertory Anthem after the Peace, an unsung Hymn of Praise is the Gloria
under its own name, and a prelude or postlude not played is left out of the
bulletin (and off To do). All but the day and time can be changed when a
service is made. (An older parish file's Sunday service times become
regular services with the usual music.)

### Rite, readings and Bible

Schedule services has these choices, remembered for next time:

| Choice | Options | What it does |
| --- | --- | --- |
| Rite | Rite II (default), Rite I | The service texts (Collect for Purity, Gloria, Creed, Confession, Peace, Great Thanksgiving, Lord's Prayer, Postcommunion, …) and the Collect of the Day in contemporary or traditional language. Rite I services also include the Prayer of Humble Access. |
| Readings | Track 1 (default), Track 2 | Which Old Testament reading and psalm to use in the Season after Pentecost. |
| Bible | NRSVue (default), NRSV | The translation offered when you paste reading texts (see [library.md](library.md#reading-texts)). |

The same three are in **⚙ Settings → Service settings** for the open service. Changing them
there affects texts added from then on.

### Eucharistic Prayer

**Eucharistic Prayer** chooses the Great Thanksgiving for new services, from
the chosen rite (remembered for each rite):

* **Dialogue and Sanctus only** (the default): "The Great Thanksgiving" (the
  opening dialogue) and the Sanctus, as items of their own.
* **Prayer A, B, C or D** (Rite II) or **Prayer I or II** (Rite I): the whole
  prayer in place of the dialogue; it begins with the dialogue and has the
  Sanctus (so the separate Sanctus is left out) and, for A, B, I and II, the
  Proper Preface. The script prints it in full.

### Prayers of the People

The standard order has the Prayers of the People between the Creed and the
Confession. **Prayers of the People** chooses the form: Forms I–VI (BCP
383-393) or the Rite I prayer "for the whole state of Christ's Church"
(BCP 328); *Usual for the rite* gives the Rite I prayer in Rite I and Form I
in Rite II. The choice is remembered. The Collects at the Prayers (BCP
394-395) are in the Library to add after the form. Services and templates
made before this have no Prayers of the People: add a form from the Library.

### Kind of service, bishop and baptism

**Service** chooses the order. *Holy Eucharist* is the Sunday or holy-day
order. Ash Wednesday, Palm Sunday, Maundy Thursday, Good Friday and Holy
Saturday are suggested from the date. The Great Vigil of Easter and the
**Event (not a service)** starts with one blank item of slides instead of
an order (see [slides-and-video.md](slides-and-video.md)). **Morning Prayer**, **Evening Prayer**, **Lessons and Carols**, ordinations of a Deacon, Priest or Bishop, **Marriage** and **Burial** are chosen by hand. These use the
Prayer Book's own order (Lessons and Carols, the traditional one) instead of
a template:

| Service | Order (BCP) |
| --- | --- |
| Morning Prayer (37, 75) | Opening Hymn, the season's Opening Sentences (Advent, Christmas, Epiphany, Lent, Holy Week, Easter, Trinity Sunday, holy days, Thanksgiving Day, or "at any time"), Confession of Sin, the Invitatory (without its "Alleluia" in Lent and Holy Week), the Venite (Christ our Passover in Easter Week), the Psalms, two Lessons each followed by a Canticle, a sermon on Sundays and holy days, the Apostles' Creed, the Prayers (Lord's Prayer and Suffrages A), the Collect of the Day, the collect for the day of the week, a Prayer for Mission, Hymn or Anthem, the General Thanksgiving, a Prayer of St. Chrysostom, Let us bless the Lord (with Alleluias from Easter Day to Pentecost) and the Grace |
| Evening Prayer (61, 115) | Opening Hymn, Opening Sentences, Confession of Sin, the Invitatory, O Gracious Light, then as Morning Prayer, with the evening collects |
| Lessons and Carols | Processional Carol, the Bidding Prayer, the Lord's Prayer, eight Lessons each followed by a Carol, the Ninth Lesson (John 1:1-14), Salutation, Collect of the Day, Closing Hymn, dismissal; **With Holy Eucharist**: Processional Carol, Acclamation, the Bidding Prayer, Salutation, Collect of the Day, the eight Lessons and Carols, the Holy Gospel (John 1:1-18), Creed, Prayers of the People, the Peace, the Eucharist. The texts are for Christmas, whatever the date |
| Ash Wednesday (264) | Salutation, Collect and readings, sermon, Invitation to a Holy Lent, Imposition of Ashes, Psalm 51, Litany of Penitence, the Peace, the Eucharist |
| Palm Sunday (270) | The Liturgy of the Palms, procession, Collect and readings with the Passion Gospel's announcement, sermon, Creed, Confession, the Eucharist |
| Maundy Thursday (274) | The usual order with the Washing of Feet after the sermon |
| Good Friday (276) | Opening and Collect, readings and the Passion (John), sermon, the Solemn Collects, Devotions before the Cross, Confession, Lord's Prayer, Concluding Prayer (no blessing or dismissal) |
| Holy Saturday (283) | Collect, readings, sermon, "In the midst of life" |
| Great Vigil of Easter (285) | Service of Light, Exsultet, Liturgy of the Word, the Renewal of Baptismal Vows (or Holy Baptism), "Alleluia. Christ is risen" and Collect, Epistle, Psalm 114, the Gospel of the year, the Eucharist |
| Ordinations (512-551) | Opening, Presentation, Litany for Ordinations, Collect, readings (the Prayer Book's first choices), sermon, Creed (deacons and priests), Examination, Consecration, the Peace, the Eucharist, After Communion with the new minister's blessing and dismissal |
| Marriage (423) | Entrance Hymn, the Exhortation, the Declaration of Consent, Collect, readings (Genesis 1:26-28, Psalm 128, 1 Corinthians 13, John 15:9-12), sermon, the Vows and Rings, the Prayers (with the Lord's Prayer), the Blessing of the Marriage and the Peace, Closing Hymn; **With Holy Communion**: the Eucharist from the Offertory with the Marriage postcommunion prayer and dismissal |
| Burial of the Dead (469, 491) | In the service's rite: the Anthems, Collect, readings (Isaiah 25:6-9, Psalm 23, Revelation 21:2-7, John 14:1-6), sermon, Apostles' Creed, Lord's Prayer, the Prayers, the Commendation, the anthem as the body is borne, the Committal; **With Holy Communion**: the Peace and the Eucharist (no Lord's Prayer before the Prayers) with the Burial postcommunion prayer, before the Commendation |

Morning and Evening Prayer take their psalms, lessons and canticles from
the Prayer Book's two-year **Daily Office Lectionary** (BCP 934-1001):
Year One begins at Advent before an odd-numbered year. Of the three lessons
appointed for the day, Morning Prayer reads the Old Testament and (Year
One) the Epistle or (Year Two) the Gospel; Evening Prayer reads the other
year's Old Testament lesson and the remaining New Testament lesson (BCP
934). Holy days have their own psalms and lessons, and Evening Prayer on
the day before a holy day or a Sunday is its eve: the eve's psalms and
lessons where the lectionary appoints them (Christmas Eve, the Eve of the
Epiphany, of Easter, Ascension, Pentecost and the holy days), and the next
day's Collect of the Day. The canticles follow the table at BCP 144-145
(Evening Prayer's Magnificat and Nunc dimittis among them); in Rite One
they are the traditional texts. A presiding bishop and the deacon's parts
do not apply (the Officiant leads), and Baptism and Confirmation are not
offered with the Office.

Marriage and Burial are white and use the proper preface (Marriage,
Commemoration of the Dead) when there is a Communion. Their readings are
one of the Prayer Book's choices; change them to the family's. The
Consecration of a Grave and the Additional Prayers (BCP 487-489, 503-505)
are in the Library. Baptism and Confirmation are not offered with them,
and a presiding bishop's blessing is not added automatically (add the
Bishop's Blessing from the Library where the rubrics allow it).

* **A bishop presides**: on the slides, bulletin and script the
  Celebrant's and Priest's parts are labelled *Bishop* (the texts are not
  changed), and the Bishop's Blessing (BCP 523) is added before the
  dismissal. Ordinations always have it. It can be turned on or off later
  in **⚙ Settings → Service settings**.
* **A deacon is serving** (on unless you turn it off; the app remembers
  your choice for the next new service): with no deacon, a priest says the
  Deacon's parts ("the Deacon or a Priest"), so they are labelled *Priest*
  on the slides, bulletin and script. With a bishop presiding they stay
  *Priest*, not *Bishop*. It can be changed later in **⚙ Settings → Service settings**.
* **Baptism → Holy Baptism**: the baptismal opening acclamation replaces
  the usual one, Collect for Purity and Salutation; the Presentation and
  Examination, the Baptismal Covenant, the Prayers for the Candidates, the
  Thanksgiving over the Water (and, with a bishop, the Consecration of the
  Chrism) and the Baptism take the place of the Creed; there is no
  Confession, and the Peace is in the Baptism.
* **Baptism → Renewal of Baptismal Vows** takes the place of the Creed.
* **Confirmation, Reception, Reaffirmation** (with the bishop): with a
  baptism, its prayers and laying on of hands follow the Baptism; without,
  the Confirmation rite (BCP 413) takes the place of the Creed, Confession
  and Peace.

These texts print in full in the bulletin by default. In **⚙ Settings → Service settings**,
*Add to this service* adds Holy Baptism, the Renewal or Confirmation to an
existing service.

### Starting from

New and scheduled services start from either:

* **Standard order**, built from the Library in the chosen rite and adjusted
  for the season: Welcome & Announcements, Entrance Hymn, Opening Acclamation
  (Easter or Lent form in those seasons), Collect for Purity, Gloria (Kyrie in
  Advent and Lent), Salutation, **the propers**, Sermon, Nicene Creed,
  Confession, Absolution, Peace, Offertory Hymn, Great Thanksgiving, Sanctus,
  Lord's Prayer, Breaking of the Bread, (Prayer of Humble Access in Rite I),
  Invitation, Communion Hymn, Postcommunion Prayer, Welcome & Announcements,
  Closing Hymn, Dismissal and the post-service announcements loop. Hymn slots hold a note until you fill
  them.
* **A template** you saved (see below), or **By season**, which uses the
  template kept for each date's season and the standard order where there is
  none. Scheduling across a change of season uses each season's template.
* **Copy of** an existing service: its order, with its own copies of the
  texts and its custom backgrounds kept, and the new day's propers each in
  the old one's place (so a Sequence hymn stays between the Epistle and the
  Gospel).

From a template or a copy, what is chosen week by week starts empty and is
on **To do** again: the hymns (their places keep their names, but a sung
Sanctus is kept), the preacher, the anthems' titles and composers, the
prelude and postlude (how the bulletin shows them is kept) and the
announcements' Google Slides link. A hymn taken out stays out.

**The propers are added automatically** from the lectionary for the date:
the Collect of the Day, the first reading and psalm (of the chosen track),
the second reading and the Gospel, with the psalm's verses from the Prayer
Book. Christmas Eve gets Christmas Day's propers, and a weekday with no
holy day of its own gets the propers of the Sunday before it. To choose a
holy day (one from the same week, for a feast kept on a weekday) or
different readings instead, use
**Library → Propers…** (see [library.md](library.md#propers)).

## Service order templates

A template is a named order of service, e.g. *Lent, Rite I* or *Easter*.
Arrange a service the way you want it for a season (items, hymn slots,
backgrounds, rite), then save it:

* **Services → Save open service as template…** (or **⚙ Settings → Service settings → Save order
  as template…**). Name it and tick the seasons to **use it automatically
  for** (Advent, Christmas, Epiphany, Lent, Holy Week, Easter, After
  Pentecost), or none to choose it by name only. The template keeps the
  order and texts, with its propers marking their places, but not the date
  or anything chosen for that week. Saving under an
  existing name replaces that template.
* The **Service order templates** card on the Services screen lists them:
  **Edit order** opens a template like a service (the top bar shows
  *Template:*; changes save automatically), **Name & seasons** renames it or
  changes its seasons, **Delete** removes it (services made from it are not
  affected).

Templates live in the app data folder under `templates/`.

## Autosave

Services in the app's folder save themselves about 1.5 seconds after you stop
editing: text, order, backgrounds, settings, everything. The top bar shows the
status:

| Status | Meaning |
| --- | --- |
| Saved ✓ | Everything is on disk. |
| Saving… | A change will be saved in a moment. |
| Not saved yet · Keep this service | The service has no file (the example, or a copy). Click to keep it with your services; from then on it saves itself. |
| ⚠ Could not save · Details | Click for the reason (for example, a full disk). |

**⚙ Settings → Save a copy…** writes a copy of the service elsewhere, for example to share it.
After that, the copy is the one that is open and being saved.

## Where services are kept

Each service is a folder in the app's data folder, named by date and title.
On macOS that's
`~/Library/Application Support/org.episcopresenter.app/services/`:

```
services/
  2026-11-15-the-twenty-fifth-sunday-after-pentecost/
    service.toml        the plan (order, backgrounds, settings)
    liturgies/          the texts, one .ewm file per item
```

These are ordinary files: back them up, or copy a folder to another computer
and open its `service.toml` with **Open file…**.

## The church calendar

Dates are named by the 1979 Book of Common Prayer calendar with the Revised
Common Lectionary:
* Advent, Christmas, the Epiphany (with the Baptism of Our Lord and the Last
  Sunday after the Epiphany), Lent, Palm Sunday and Holy Week, Easter,
  Ascension, Pentecost, Trinity Sunday, the Sundays after Pentecost with Proper
  numbers, Christ the King, and All Saints' Day.
* The lectionary year (A, B or C) changes on the First Sunday of Advent.
* Each day gets its season colour.
