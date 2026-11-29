# Adua

Adua is a music, tablature, and chord chart editor for Windows. Write, edit and play music in tablature and standard notation, and make chord charts: lyrics with the chords above them, ready to print.

It is a clean-room clone of Guitar Pro 8, generated with [Craft Anything](https://github.com/storytold/craft-anything). The goal is a good music editor rather than an exact copy.

**It is an early version for trying out.** Save your work often, and keep a copy of any song you care about before editing it.

![Adua editing a song for guitar and bass, with the editing palette, the score and the track mixer](docs/readme/editing.png)

## Features

- **Write songs** for guitar, bass, drums, keyboard and other instruments, in tablature, standard or numbered notation, with fretboard, keyboard and drumkit views to click notes in.
- **Play them back** with the built-in sound or a MIDI device, with a mixer, looping and a speed trainer.
- **Fine-tune how notes sound:** how long they last, how early or late they start and how loud they are.
- **Keep your existing songs:** open Guitar Pro, MusicXML, MIDI and text tab files, and save songs that Guitar Pro 8 opens, keeping most of the settings its files already have.
- **Export and print** to Guitar Pro, MIDI, MusicXML, text tab, PDF, images and audio, and convert many files at once.
- **Find chords and scales** on the fretboard, or click some notes and see what chord they make.
- **See how keys relate** on the circle of fifths, with each key's signature, scale and chords.
- **Make chord charts** from lyrics and chords, transpose them and print them.
- **Arrange your workspace** with panels you can move, float or pop out into their own windows.
- **Ask an assistant** (optional) about your music or about Adua, or for chords to go with your lyrics.

The assistant uses Ollama or Claude, and nothing is sent until you ask. With Claude, your question and the related parts of your song or chart go to Anthropic; Claude Code also adds your account's email address, your operating system, the date and the top folder of your system drive.

Not there yet: importing TablEdit and Power Tab files. Not planned for now: Guitar Pro's recorded sound banks and effects, the pedalboard, audio tracks and line-in.

## Screenshots

**Writing a drum part with the drumkit view**

![A drum part in the score, with the drumkit view below it showing each sound of the kit](docs/readme/drums.png)

**A chord chart**

![A chord chart open for editing, with its sections and playing order beside the printed page](docs/readme/chart.png)

**Chords and scales: browse scales, arpeggios and chords, or name the notes you click**

<p align="center">
<img src="docs/readme/scales.png" alt="Scales: the notes of C major over the whole fretboard" width="49%">
<img src="docs/readme/arpeggios.png" alt="Arpeggios: the notes of a D minor arpeggio over the whole fretboard" width="49%">
<img src="docs/readme/chords.png" alt="Chords: E sus4 on the fretboard, with fingerings to choose from" width="49%">
<img src="docs/readme/identify.png" alt="Identify: three clicked notes named F sharp sus4, with other names and matching scales" width="49%">
</p>

## Install

Download the installer or the portable zip from the [Releases page](https://github.com/CodeGator/Adua/releases). The installer isn't signed yet, so Windows may warn that the publisher is unknown: choose **More info → Run anyway**.

## Feedback

The most useful help is to try Adua with your own songs and report what goes wrong on the Issues page, with the song file when you can share it. Adua isn't taking code contributions or pull requests for now.

## Development

Adua is written in Rust, and I'm a .NET developer using it as a way to learn the language, so suggestions are welcome. To build it, see the [development notes](docs/development.md).

## License

Adua is free software under the [GNU General Public License, version 3 or later](LICENSE).

"Clean room" means Guitar Pro was never opened, run, decompiled or read to build Adua: it was built from screenshots, the public user guide and community-documented file formats. Adua has no connection with Arobas Music; Guitar Pro is their trademark, used here only to say which program Adua imitates and which files it opens.
