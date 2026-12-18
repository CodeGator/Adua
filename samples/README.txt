Example files to open in Adua (File > Open).

Morning Walk.gp             The demo song as a Guitar Pro file (the format Guitar Pro 8 opens).
Morning Walk.musicxml       The demo song as MusicXML. Guitar Pro 8 and other notation
                            programs import it.
Morning Walk chart.gcx      A chord chart (made-up words). Chord charts are saved only as
                            .gcx files, never as Guitar Pro files.

The first two are exported from the demo song, and can be made again with:
    adua --convert demo "samples/Morning Walk.gp"
    adua --convert demo "samples/Morning Walk.musicxml"

Five original songs, also on the start screen's examples list (File > New, Examples):

Hollow Road Breakdown.gp    A bluegrass tune in G: fiddle, banjo, guitar and bass.
Midnight Highway.gp         A rock tune in E minor: two guitars, bass and drums.
Little Minuet.gp            A classical minuet in C for violin and piano, in 3/4.
Slow Burn Shuffle.gp        A twelve-bar blues in A, twice through, with a shuffle feel.
Golden Tonight.gp           A pop tune in C with a sung melody and words, piano, guitar, bass and drums.

They are written as text in src/app/samples.rs, and can be made again with:
    adua --convert sample:bluegrass "samples/Hollow Road Breakdown.gp"
(the names are bluegrass, rock, classical, blues and pop).

Files the tests use (saved by Guitar Pro 8) are in tests/fixtures/.
