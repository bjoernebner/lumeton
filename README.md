<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src/ui/public/brand/lumeton-wordmark-outlined.svg">
    <img src="src/ui/public/brand/lumeton-wordmark-on-light.svg" alt="Lumeton" width="400">
  </picture>
</p>

Lumeton is free DMX lighting software for musicians. Program your light show on a timeline right under your song, or play it
live on pads. If you know a DAW, you already know your way around. It's open source and runs on Windows, Mac and Linux.

## Why I built it

Hi, I'm Björn. Musician, programmer, tinkerer. I wanted a proper light show for my band, without anybody standing at a desk.

Light is half the show. For me it matters as much as the sound, and plenty of musicians I know see it the same way. You know
those three lights in the corner, on their last legs and so bored by your show they'd pull their own plug if they could? Or
the house tech who didn't read your rider, again, and just flips the PAR cans in the back through red, blue and green all
night? Come on. Every band knows that one. It just doesn't cut it. People notice when somebody gave a damn.

So I went looking for software, and this is what I found:

- Way too complicated. I want to play a gig, not get a degree in lighting.
- Barely anything built around music.
- Programs that decide for themselves what the light does. Nope. My show, my design, and the same one every night.
- Expensive subscriptions, or stuff that only runs on its own hardware.
- Programming light with MIDI notes. MIDI was never meant for that, and every change is a pain in the ass.
- New stage, new problem. A technician tours with you, or you program the whole thing again for every gig, or you lug your
  own lights around.
- And none of it was any fun.

I've been bitching about this with other musicians for years. Same story everywhere. So I built the damn thing myself.

## Two ways to play

### Arrange: program it

Your song on a timeline, the light on tracks right below it. Drop in your effects, hit play, done. The show runs by itself,
the same every night, and your hands stay on your instrument.

![Arrange: a song on the timeline, and the light it makes on the stage](website/media/arrange.webp)

### Perform: play it live

Put your lighting looks on pads and smash them live, with your mouse or a MIDI controller. They land on the beat, even if you
don't. For DJs, jams and that one song that never goes the same way twice.

![Perform: pads for every track, and buttons that launch a whole row](website/media/perform.webp)

Or do both: the song runs, you hijack a few tracks with the pads for as long as you like, and the rest keeps following the
timeline.

## The fun part

Lumeton has everything you need for a kick-ass light show, and it doesn't nerd you to death on the way there. If you want to
get into the details, go ahead. But I hardly know a program that gets you to a fat show in sync with your music this fast.
Okay, except the ones that make something up live. But we're artists. Nobody makes up our show but us.

Then you get to play it. Fire your looks from the pads and mess with the mixer: moving heads up, speed cranked for the last
chorus, the whole stage in another color. With a MIDI controller it's even more fun.

And the big one: play the gig with the lamps of the venue and don't touch your show. Map your groups to whatever hangs there
and you're good to go. You can do that at home before the gig, the stage is on your screen.

If you want to turn it up to eleven, build your own effects, patch the venues you play and share all of it with other people.
Lumeton was always meant to be a community thing. From a musician, for musicians, free for everybody.

## Who it's for

96% of musicians. I stole that idea from [Bluefin](https://projectbluefin.io). Most features in most software are hardly
ever used, so I build what nearly all of us need and kick out the rest.

If you work in a theater and need an aim function, or you dream in DMX channels, Lumeton isn't for you. No hard feelings.

## Works with

| | |
|---|---|
| **Lamps** | Many are built in, from the [Open Fixture Library](https://open-fixture-library.org) and [QLC+](https://www.qlcplus.org). For others you import a file (GDTF, QLC+, Open Fixture Library or Lightkey) or type in the channels from the manual. |
| **DMX** | Art-Net, Enttec DMX USB Pro, Enttec Open DMX USB, IMG Stageline DMX-1USB. The Enttec DMXIS, the USB interfaces of DMXking (like the ultraDMX Micro and the ultraDMX MAX) and the Eurolite USB-DMX512 PRO (first model, MK2 and cable) should work too, because they talk to the computer like the Enttec Pro. If you have the Eurolite cable, pick `Eurolite USB-DMX512 PRO MK2` in `settings › dmx`. Got any of these? Let me know if it runs smoothly or if something's acting up. |
| **DAW** | A MIDI program change picks a program and starts it. Set `tempo` to `midi` and Lumeton follows the MIDI clock of your DAW. Hit play in the middle of the song and the light starts there too. A MIDI note holds a finished look on its pad for as long as it sounds, for jamming in Ableton's Session View. The `ⓘ` in `settings › midi` tells you which note plays which pad. |
| **DJ software** | Anything with Ableton Link, like Traktor, Serato, rekordbox or djay. Lumeton rides your beat and keeps its hands off your tempo. |
| **MIDI controllers** | Akai APC40 mkII, APC mini mk2 and MIDImix, Korg nanoKONTROL2, Novation Launchpad and Launch Control XL 3 |

## Installing

Download a file from [Releases](../../releases):

| | |
|---|---|
| **Windows** | `Lumeton-windows-setup.exe` installs Lumeton, `Lumeton-windows.zip` runs without installing: unpack it first, then start `lumeton.exe`. |
| **Mac** | `Lumeton-mac-apple.dmg` for a Mac with an Apple chip, `Lumeton-mac-intel.dmg` for one with an Intel chip. `About This Mac` in the Apple menu tells you which one you have. |
| **Linux** | `Lumeton-linux.flatpak` installs Lumeton, `Lumeton-linux.AppImage` runs without installing. |

Windows and macOS will whine at the first start, because I don't pay either of them for a digital signature. On your Mac you
allow Lumeton under `System Settings › Privacy & Security`. If it then asks for your documents and the local network, say
yes: your shows live in your documents, and Art-Net needs the network.

Or do yourself a favor and use Linux. Not because of Lumeton, that's the same everywhere. Because unlike those two, it shuts
the fuck up and does what you tell it.

After that a short tour gets your first light going, and `File › Open Demo Show` has a finished show to take apart.
For the rest there's the [Quickstart](QUICKSTART.md): one gig, from your couch to the stage. It's also under `Help`.

The Mac version is the newest of the bunch and has seen the least testing. So if you're on a Mac, tell me how it goes.

## Free, open source and built for the stage

Lumeton is free and open source software. I designed it from the ground up for the tough demands of professional musicians.
I use it myself, and personally I think it's fit for professional gigs.

If you're not a nerd like me and have no idea what all of that means, here it is in a nutshell:

- **Free and open source:** yes, really free. So no need to shake down your bass player, who blew all his money on weed
  again instead of buying new strings, that cheap bastard. You can take Lumeton apart, look inside, rebuild it and pass it
  on. The shows you make with it are yours. If you pass on your own version, it stays under the [same license](LICENSE)
  (AGPL-3.0), names me as the author and gets a name of its own. [NOTICE](NOTICE) has the fine print.
- **No guarantees:** there is no way I can test every lamp, every interface and every controller, and an update can break
  things. I'll do my best to avoid that, but I won't drag along bad ideas just so that every old show looks the same down to
  the last pixel. If that ever hits you: the old versions stay under [Releases](../../releases).

I put a hell of a lot of work into this so that it won't let you down, and I hope you have as much fun with it as I do. I'm
happy about any feedback.

But if you want to sue me because I screwed up your show, I'll point my finger at you and laugh.

## Feedback, problems, questions

- **You tried it on real gear?** Tell me which lamp, interface or controller, and how it went. Good news counts too.
- **Something is broken?** `Help › Report a Problem` opens an issue here with the details already filled in.
- **You're missing something?** Feature requests are welcome. [Open an issue](../../issues) and tell me what problem you're
  trying to solve. If somebody already asked for it, give that issue a 👍. When enough people have the same problem, I'll look
  into building it.
- **Anything else?** Just [open an issue](../../issues).

## Building it yourself

```sh
cd src
./build.sh --linux    # or --windows, on a Mac --mac
./run.sh             # starts the Linux build
```

[CONTRIBUTING.md](.github/CONTRIBUTING.md) says what you need for it.

## Thanks

The demo show plays to two songs from Pixabay: [Sport - Sports Rock Music](https://pixabay.com/music/rock-sport-sports-rock-music-597971/)
by [lNPLUSMUSIC](https://pixabay.com/users/lnplusmusic-47631836/) and
[Deep House - Deep House Music](https://pixabay.com/music/deep-house-deep-house-deep-house-music-339703/)
by JonasBlakewood. Give them a listen.
