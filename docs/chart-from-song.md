# Charts and lead sheets from a song, and songwriting tools

Status: shelved. The owner likes these but they are not ready to build, and **nothing here is
agreed or planned**: don't start unless asked. This file only keeps the thinking so far; the list
of what might be built is `docs/roadmap.md`. Moved here from the handoff on 2026-12-14.

## Songwriting tools

A lyric view with syllable counts, a rhyme scheme and a rhyme finder. The CMU Pronouncing
Dictionary (2-clause BSD) is American English only and has no word frequencies; none chosen.

## A chord chart from a song

File > New Chord Chart from Song; medium effort. Settled with the owner 2026-12-09: a separate
file with no link back, so editing the score later never changes the chart.

It assumes a vocal track and a guitar track, bars marked with section names, and chord names
already on the guitar beats (no arpeggios or fingerpicking, no guessing names from notes;
`theory::identify` could name chords from notes later).

Steps:

1. Cut sections at the markers.
2. Join lyric syllables into words.
3. Put each chord above the syllable on or after its beat.
4. Write singing-free bars as bar lines.
5. Write a repeated chord once.
6. Fill in key, time and title.

Repeat signs go in the chart's map as extra entries (the chorus, then a "repeat chorus"), not by
copying sections.

Open: where a lyric line ends (the score has no lyric lines; a setting is the likely answer) and
verse 2 with different words.

## A lead sheet from a song

File > New Lead Sheet from Score. Raised 2026-12-09 from a worship lead sheet the owner showed:
melody on one treble staff, typeset chord symbols over it, two stacked lyric lines, boxed section
labels, 1st and 2nd endings, text cues, a key box.

Not a new file format: it is a one-off copy of the song as an ordinary score with only the melody
track, the guitar track's chord names copied onto it, the lyrics, and a lead-sheet layout. It
shares most of its work with the chord chart idea above.

Missing today, biggest first:

1. Several lyric lines per track (a beat holds one syllable; Guitar Pro keeps several, which would
   need checking before relying on it).
2. Typeset chord symbols (superscripts and stacked slash chords; they draw as plain text).
3. A view that shows another track's chord names over the vocal staff.
4. The page furniture (key box, boxed section labels, stacked cues).

A single-verse version is far cheaper. The owner said not to tackle it yet.

## Other shelved ideas

Chart playback, an idea recorder, drafts and spare lines, a song catalog. No notes beyond the names.
