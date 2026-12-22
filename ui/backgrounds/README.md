Bundled background artwork: the parish's designs, a set per season.

* `green/`: green.
* `white/`: white (Christmas, Easter, feasts).
* `advent/`: blue, and violet in Advent.
* `lent/`: violet (Lent).
* `blood-red/`: red in Holy Week (Palm Sunday, Maundy Thursday).
* `black/`: black (Good Friday, Holy Saturday).
* `bright-red/`: red on other days (Pentecost, martyrs).

Each set has, named by what it is for (all 1920×1080):

* `sanctuary-prayers`: the light glass behind prayers.
* `sanctuary-title`: the coloured glass behind readings and title cards.
* `sanctuary-psalms`: the charcoal glass behind psalms.
* `sanctuary-hymn` (some sets): the background for hymn words.
* `stream-prayers`: the dark panel, text at the left.
* `stream-hymn`: the light wide panel for hymns.
* `stream-bar-bottom`: the bar across the bottom (psalms, Eucharistic
  Prayer, Gospel).
* `stream-lower-third`: the lower-third box on a blue key (readings, sermon,
  announcements).
* `stream-lower-third-box`: the same box on a transparent layer, drawn over
  any key colour.
* `stream-welcome`: the welcome window (before and after the service).

A set may lack one (Advent and Lent have no `sanctuary-psalms`);
`ARTWORK` in `ui/js/backgrounds.js` says which file stands in. They replace
the drawn built-in designs. `paper/` holds the old paper and the heavy
paper for a reading's text. See docs/backgrounds.md.

Service-specific images belong in a `backgrounds/` folder beside the service
plan, not here. A parish's own sets are made in the app (⚙ Settings →
Background sets…) and kept in the parish library, not here.
