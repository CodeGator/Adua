# Adua

Adua is a toolkit for musicians, running on Windows. Write, edit and play music in tablature and standard notation, and make chord charts: lyrics with the chords above them, ready to print.

**It is an early version for trying out.** Save your work often, and keep a copy of any song you care about before editing it.

<p align="center">
  <a href="https://github.com/CodeGator/Adua/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/CodeGator/Adua?style=flat-square&label=release&labelColor=171b24&color=ffbf5a"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-ffbf5a?style=flat-square&labelColor=171b24"></a>
  <br>
  <img alt="Runs on Windows x64" src="https://img.shields.io/badge/runs%20on-Windows%20x64-ffbf5a?style=flat-square&labelColor=171b24">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-ffbf5a?style=flat-square&labelColor=171b24&logo=rust&logoColor=white">
  <a href="https://github.com/CodeGator/Adua/issues"><img alt="Bug reports are welcome" src="https://img.shields.io/badge/bug%20reports-welcome-ffbf5a?style=flat-square&labelColor=171b24"></a>
  <a href="https://github.com/CodeGator/Adua/discussions"><img alt="Join the discussions" src="https://img.shields.io/badge/discussions-join%20in-ffbf5a?style=flat-square&labelColor=171b24&logo=github&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://github.com/CodeGator/Adua/releases/latest"><img alt="Download Adua for Windows" height="40" src="https://img.shields.io/badge/Download%20for%20Windows-171b24?style=for-the-badge"></a>
</p>

![Adua editing a song for guitar and bass, with the editing palette, the score and the track mixer](docs/readme/editing.png)

## How Adua started

Adua started as a clean-room clone of Guitar Pro 8, made with the [Craft Anything](https://github.com/storytold/craft-anything) application. All the changes and additions since then were made afterwards. The goal is a good music editor rather than an exact copy.

"Clean room" means Guitar Pro was never opened, run, decompiled or read to build Adua: it was built from screenshots, the public user guide and community-documented file formats. Adua has no connection with Arobas Music; Guitar Pro is their trademark, used here only to say which program Adua imitates and which files it opens.

## Features

- **Write songs** for guitar, bass, mandolin, banjo, drums, keyboard and other instruments, in tablature, standard or numbered notation, with guitar fretboard, bass, mandolin, banjo, keyboard, drum kit and drum staff views to click notes in.
- **Play them back** with the built-in sound or a MIDI device, with a mixer, looping and a speed trainer, and choose how the score shows what is playing, in your own colour.
- **Follow along with falling notes:** for a keyboard, fretted or drum track, watch its notes drop onto a piano, the strings or the drum kit as they play, with the chord names beside them, in place of the score.
- **Add harmony:** a third, sixth or octave above or below a part, into a new track or one you have, following the key and the chords.
- **Change instruments during a song:** give a track more sounds and choose the bars where it switches.
- **Fine-tune how notes sound:** how long they last, how early or late they start and how loud they are.
- **Keep your existing songs:** open Guitar Pro, MusicXML, MIDI and text tab files, and save songs that Guitar Pro 8 opens, keeping most of the settings its files already have.
- **Export and print** to Guitar Pro, MIDI, MusicXML, text tab, PDF, images and audio, and convert many files at once.
- **Mark up a score** with a red, blue, green or orange pen in four widths, a highlighter and an eraser, drawn anywhere on a page without changing the music. The markup is never saved, and prints while it shows.
- **Find chords and scales** on the fretboard, or click some notes and see what chord they make.
- **Train your ear:** name notes, intervals and chords Adua plays, answering with buttons or, for notes and intervals, on the fretboard.
- **Tune up** through a microphone or line input, from one strum or one string at a time.
- **See how keys relate** on the circle of fifths, with each key's signature, scale and chords, and try out chord progressions in any key, then add one to a chord chart or write it into a score as chord names or a strum pattern.
- **Make chord charts** from lyrics and chords, transpose them and print them, show them as Nashville numbers or Roman numerals, and bring songs in or send them out as ChordPro.
- **Find a key and capo:** easier chord shapes for the same sound, or a key that suits your voice, with your range chosen from a list or sung.
- **Play from the screen:** show charts full screen in large type, turn pages with keys, a foot pedal or a MIDI switch, and line songs up in set lists.
- **Adjust how a score is laid out** in Design mode: stretch or shrink bars, drag beats sideways and choose how many bars go on each line, with a layout kept for each view.
- **Arrange your workspace** with panels you can move, float or pop out into their own windows.
- **Ask an assistant** (optional) about your music or about Adua, or for chords to go with your lyrics.
- **Use your own AI app with a score** (optional, over MCP): ask Claude Code or another app that speaks it about the keys, chords, hard passages and capo frets of your files, or have it set chord names, transpose, add a track or write a chord chart. Changes go in a new copy, or wait for your Apply in the open file.

The assistant uses Ollama or Claude, and nothing is sent until you ask. With Claude, your question and the related parts of your song or chart go to Anthropic; Claude Code also adds your account's email address, your operating system, the date and the top folder of your system drive. Other AI apps can't reach your scores until you switch that on; what they read goes to that app and to whoever provides its model.

Opens Power Tab files (.ptb, versions 1.5 and 1.7) and TablEdit files (.tef, from TablEdit 2.x on). Not planned for now: Guitar Pro's recorded sound banks and effects, the pedalboard, audio tracks and line-in.

## Screenshots

**Bass, mandolin and banjo necks to click notes in**

![The bass, mandolin and banjo views, each showing the notes of a beat on its neck](docs/readme/necks.png)

**Falling notes: a track's notes drop onto its instrument as they play, with the chord names beside them**

![A piano track's notes falling onto the keys, which light as they sound, with chord names down the left](docs/readme/falling.png)

**The drum kit view: pieces flash as they are played, and a click adds or removes them**

![A band song on its drum track, with a picture of the drum kit below and the kick and crash lit](docs/readme/kit.png)

**Writing a drum part with the drum staff view**

![A drum part in the score, with the drum staff view below it showing each sound of the kit](docs/readme/drums.png)

**A chord chart**

![A chord chart open for editing, with its sections and playing order beside the printed page](docs/readme/chart.png)

**Chords and scales: browse scales, arpeggios and chords, or name the notes you click**

<p align="center">
<img src="docs/readme/scales.png" alt="Scales: the notes of C major over the whole fretboard" width="49%">
<img src="docs/readme/arpeggios.png" alt="Arpeggios: the notes of a D minor arpeggio over the whole fretboard" width="49%">
<img src="docs/readme/chords.png" alt="Chords: E sus4 on the fretboard, with fingerings to choose from" width="49%">
<img src="docs/readme/identify.png" alt="Identify: three clicked notes named F sharp sus4, with other names and matching scales" width="49%">
</p>

**The circle of fifths: each key's signature, scale and chords**

![The circle of fifths with D major chosen, showing its signature, scale, chords and nearby keys](docs/readme/circle.png)

**Number charts: chords as Nashville numbers or Roman numerals**

![A chord chart with its chords shown as Nashville numbers, beside the setting that chooses them](docs/readme/numbers.png)

**Stage mode: play from the screen, turning pages with keys, a foot pedal or a MIDI switch**

![A chord chart full screen in large type on a dark background, in two columns](docs/readme/stage.png)

**Set lists: your songs in playing order**

<p align="center">
<img src="docs/readme/setlist.png" alt="A set list of four songs, with buttons to order them and start stage mode" width="60%">
</p>

**Ear training: name intervals and chords**

<p align="center">
<img src="docs/readme/ear.png" alt="Ear training after an answer, with the right interval in green and the notes on the fretboard" width="80%">
</p>

**Ear training's Pitch tab: hear a note and name it**

<p align="center">
<img src="docs/readme/pitch.png" alt="The pitch trainer after a wrong answer, with the right note in green and its places on the fretboard" width="80%">
</p>

## Install

Download the installer or the portable zip from the [Releases page](https://github.com/CodeGator/Adua/releases). The installer isn't signed yet, so Windows may warn that the publisher is unknown: choose **More info → Run anyway**.

## Feedback

The most useful help is to try Adua with your own songs and report what goes wrong on the Issues page, with the song file when you can share it. Adua isn't taking code contributions or pull requests for now.

## License

Adua is free software under the [GNU General Public License, version 3 or later](LICENSE).

Copyright © 2026 Martin Cook.
