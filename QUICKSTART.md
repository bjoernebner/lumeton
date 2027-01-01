# Quickstart

Nobody reads manuals. Me neither. So this isn't one.

It's one gig, from your couch to the stage. Along the way you'll see pretty much everything Lumeton can do, and where it
hides. It takes about one trip to the toilet.

You can't break anything. `Ctrl+Z` takes back your mistakes (on a Mac it's always `Cmd` instead of `Ctrl`), and as long as
you haven't picked a DMX output, not a single lamp out there will hear from you.

## The one idea you need

You know backline. There's a drum kit on stage that isn't yours, and your drummer plays the same song on it anyway. Nobody
writes a new part because the toms are blue.

Lumeton works the same way:

- A **group** is the musician. Your PARs, your moving heads, whatever plays together. Every group is a track.
- An **effect** is what it can play: a pulse, a chase, a rainbow. Yes, there's a rainbow. We all have to live with that.
- A **clip** is an effect on a track, for as long as you want it there.
- A **program** is one timeline with its own pads. Usually that's one song. If your whole set sits in one timeline, make it
  one long program. If you're a DJ, it's just your pads.
- A **stage** is the venue with every lamp that hangs in it. That's the backline.
- The **show** is the file with all of it: programs, groups, effects and stages.

New venue, same song. You just tell each group what it's playing on tonight. And if the house has no moving heads, that
group sits this one out. Like your keyboard player when nobody brought the keyboard.

One more thing, and it saves you an hour of swearing: **brightness and color are two different groups.** `PARs Dim` says how
bright, `PARs Color` says which color. So you can change the color and the beat keeps pumping. It also means that color
without brightness is just a very colorful darkness.

Moving heads get a third group for where they point. And everything else a lamp can do, gobos for example, goes into a
`Scene` group (fixed values with a name) or a `Generic` one (effects on any channel you like).

## First light

When you start Lumeton for the first time, it asks you for a stage and walks you to your first light. Do it, it's short. You
find it again under `Help › First Light Tour`. After that, open `File › Open Demo Show`, hit `Space` and take the thing
apart. You need no lamps for any of this, the stage is on your screen.

What's where:

- **Top left:** `arrange`, `perform` and `monitor` are for the show. `effect`, `patch` and `assign` are the homework.
- **Left:** the browser. `factory` comes with Lumeton, `user` is your own stuff for every show, `show` is what's in this
  file.
- **Right:** the inspector. It shows whatever you clicked last.

A click selects, a double-click opens, a right-click knows the rest. That's true everywhere.

## Arrange: program it

![Arrange: a song on the timeline, the tracks below it and the mixer](website/media/arrange.webp)

**Get your song in.** Drop the audio file on the timeline, right above the tracks, and type in the tempo. No audio? Works
too, then you program to the bars. Right-click up there for a marker. It holds a name, a tempo and a meter, so your song may
change both halfway through. Prog people, I see you.

**Get some light in.** Drag an effect from the browser onto a track. Move it, pull its edges. Drag the little squares in its
top corners and it fades nice and slow, like your dream of making it big every time you get paid with a case of warm beer.
`Ctrl+C`, then `Ctrl+V` puts a copy at the playhead, and every further `Ctrl+V` puts the next one right behind it. That's
your second verse done.

**Swap it.** Wrong effect? Drop another one right on the clip. Position, length, fades and mode stay, only the knobs start fresh.
And when you pull an edge, the effect stays on its beat, you just see more or less of it.

**Bend it.** Click a clip and the inspector shows its knobs. `Rate` is how fast, `Size` how much, `Spread` how far the lamps
are apart in time. If a value should move, click the little curve beside it. Double-click the clip to draw that curve, or let
`Insert Shape…` do it.

<img src="website/media/clip.webp" width="360" alt="The inspector of a clip: mode, x with its arrow, and the knobs Rate, Size and Spread, each with a curve beside it">

**Turn it around.** This one's easy to miss, and it makes a whole bunch of looks out of one effect. Many effects run across
your lamps, and with `x` in the inspector you pick what they run along: the `column` or the `row` of the group's grid. If the
group holds a zone, it's `width`, `depth` or `height` of that corner of the stage. The arrow beside it says which way:

| Direction | What it does |
|---|---|
| `forward` | From the first lamp to the last. |
| `reverse` | The other way round. Who would have thought. |
| `center out` | From the middle to both sides. Instantly looks expensive. |
| `edges in` | From both sides to the middle. |

Some effects fill an area, `Fire` for example. They have a `y` too, and an `aspect`: `keep` makes sure a circle stays a
circle, `stretch` pulls it until it fills the whole group. And if a clip has no `x` at all, its effect does the same on every
lamp, so there's nothing to turn around.

**Stack it.** Tracks are layers: the lower one covers the ones above. If two of them hit the same lamps, the `mode` of the
clip says who wins. Those are blend modes, you know them from Photoshop. You know, that program your buddy Steve slipped you
on a USB stick, and that's been rotting on your drive ever since because you have no idea how to use it. Don't look at me
like that, you know exactly what I'm talking about, you cheeky little rascal.

| Mode | What it does |
|---|---|
| `Override` | I'm here now, everybody else shut up. |
| `Lighten` | The brighter one wins. |
| `Darken` | The darker one wins. Good for punching holes into things. |
| `Screen` | Both make it brighter, but gently, and never past full. |
| `Additive` | For colors. Red and green on the same lamp make yellow, like real light does. |
| `Relative` | For moving heads. Adds its movement on top, so a small circle rides along on a slow sweep. |

## Perform: play it live

![Perform: pads for every track, and buttons that launch a whole row](website/media/perform.webp)

Same tracks, now as columns, with your clips on pads. Click the left edge of a pad and it starts on the next beat. If you're
a hair late, it still counts as on time. Try that with your bass player.

- **A pad beats the timeline.** While it plays, its track ignores the arrangement. `stop` gives the track back. So the song
  can run by itself while you hijack a track or two.
- **The buttons on the right launch a whole row.** That's a cue: one push, the whole stage changes. An empty pad in the row
  stops its track.
- **Every pad knows what comes next.** `loop` goes on until you stop it, `once` plays once and leaves, `next` and `previous`
  go on with the pad below or above. That's how you chain them.
- **Hold `Shift` while you press** and it's a flash: on right now, off when you let go. This one's for strobes and for
  people with no self-control.

Below sits the mixer, in both views. `speed` and `blend` do what they say. `scale` squeezes the lamps together until they
all do the same, or pulls them further apart. Hold `Alt` and you turn that knob on all tracks. `M` mutes, `S` solos, and `B`
is blind: your screen shows only that track, and nothing changes in the room. Mute it first and you can try things out in
the middle of the gig without anybody noticing. The strip on the right is for everything at once. Its `hue` turns all colors
except the ones in your scenes, which is a stupid amount of fun.

And `Ctrl+B` is blackout. For the end of the song, or for when shit hits the fan.

## Effects: use them, bend them, build them

![An effect as a network of nodes](website/media/effect.webp)

Double-click an effect and you see what it's made of: little boxes with wires. A sine here, a chase there, out comes light.
`Rate`, `Size` and the other knobs of a clip come from here too, and you can add your own with `+ control`.

The ones from `factory` are read-only. `Import to Show` gets you a copy you can tear apart. If it turned out great, `Export
to Library` keeps it for all your shows, or you export it as a file and give it to somebody.

Too short, too complicated? Take a copy and pull a few wires. The preview at the bottom right shows you what your
effect does, live. So don't be scared, have fun and try things out, you won't break anything. This isn't a scientific paper, and
I'm not your math tutor who bores you to death.

And if you take one look at those wires and close the tab again: totally fine. You can play kick-ass shows for years without
ever coming back here.

## The venue: somebody else's lamps

This is the part everybody dreads, and one of the reasons I built the whole thing. You can do most of it at home, in your
underwear.

**1. Hang the lamps, in `patch`.** Make a new stage, or take one from `factory` that's close enough. Then drag the lamps
from the browser onto it and type in the DMX addresses the house gave you. Your lamp isn't in there? Load its file (GDTF,
QLC+, Open Fixture Library or Lightkey), or build it from the table in its manual. You don't need all of its channels.
Brightness and color get you through most gigs, nobody will miss the macro for "Sound Mode 3".

**2. Hand out the instruments, in `assign`.** Pick a group and drag its lamps into the grid. The order in the grid is the
order a chase runs through them, and an empty cell is a rest. A group can also hold a zone, and then it simply takes
everything in that part of the stage. With a `mask` it fades out toward one side of the zone, or toward both. Nothing here
for a group tonight? `leave out`, and it stops complaining.

![assign: the group Heads Dim, its lamps on the stage and in its grid](website/media/assign.webp)

**3. Plug it in.** `settings › dmx` lists your interfaces and Art-Net nodes. Give yours a universe. From now on it's real.

**4. Check it.** At the bottom right of `patch` sits `check`. Hit `start` and Lumeton turns on one lamp after the other, and
you say what you see. Wrong one lights up? Nothing lights up? The head goes left instead of right? You say so, and Lumeton
shows you how to fix it. Better now than in the first chorus.

![patch: check has turned on the first PAR and asks what you see](website/media/check.webp)

<img src="website/media/club.webp" width="49%" alt="The same moment of the same show in a club"> <img src="website/media/wedding.webp" width="49%" alt="And at a wedding">

And your songs? You didn't touch them. That's the whole trick. The show keeps every stage you've played. So next year,
when you're back gigging in that rathole where the boiler room is also the backstage, you just click its name.

## Playing with others

The first four sit in `settings › midi`.

![settings, midi: the groups programs, daw and controllers](website/media/midi.webp)

**A MIDI controller.** Pick its profile under `controllers`. Pads are pads, faders are faders, done.

**Programs from the stage.** Choose your device under `programs`. Program change 1 starts the first program, 2 the
second, and so on. A DAW can send that, and so can the floorboard of your guitarist. Finally it's good for something. If
you start your DAW in the middle of the song or loop a part of it, Lumeton goes to the same place. Ableton only sends
that with the MIDI clock type `Song`.

**Pads from your DAW.** For jamming in Ableton's Session View, for example. A MIDI note holds a pad for as long as it
sounds:

1. Send MIDI from your DAW to `Lumeton`. On Linux and Mac that port is just there while Lumeton runs. Windows can't do that
   by itself, you need something like [loopMIDI](https://www.tobias-erichsen.de/software/loopmidi.html) in between.
2. In Lumeton choose that port under `daw`.
3. The MIDI channel is the track, the note is the row: C1 is the first one, C#1 the second. Channel 16 plays the whole row.
   If the wrong pad lights up, your DAW counts its octaves differently. C1 means note 36 here.
4. Make the note as long as the look should last. Loop the clip and the look loops with it.

**Somebody else's tempo.** `tempo` says who counts: the `markers` in your program, your finger (`tap`), a MIDI clock
(`midi`) or DJ software with Ableton Link (`link`). With the last three your arrangement and your pads run along in that
tempo. The audio of your song shuts up, somebody else is making the music now. Your markers still set the meter, but not
the tempo. And if you jump around in Lumeton while the others play on, you're out of sync. That's not a bug, that's you.
With `tap` and `midi` you get keys beside the time display that push the beat into place when it's off.

**A tablet.** `File › Remote Access` gives any browser in the same network access, with a code. So you can stand in front of the
stage and see what the audience sees, instead of running back and forth like an idiot.

**A second screen.** `View › New Window`, as many as you like.

**Drunk people.** `lock` at the top right. Now somebody can put a beer on your keyboard and the show goes on. No key and no
click changes the light anymore, except the blackout button on the screen. The beer in the keyboard remains your problem.

## Help, it's dark

It happens to everybody. Go down the list:

- **`blackout` is on.** It's always blackout.
- **A fader is down.** `dim` on the right, or `blend` of the track. Or somebody left an `S` on.
- **There's color, but no brightness.** See above. I told you.
- **The group holds no lamps on this stage.** Then there's a little triangle beside its name.
- **It's bright on your screen, but not in the room.** Look at the bottom right. If it says `dmx off`, no interface has a
  universe. If it doesn't, check the cable. Yes, really. Check the damn cable.

Still dark? Go to `monitor` and click the lamp. The `fx chain` tells you step by step who does what to it, down to the value
that goes out through the cable. And the `log` at the bottom left knows what went wrong.

<img src="website/media/fx-chain.webp" width="360" alt="The fx chain of a PAR: from dark, through the clip on its track and the master, to full light">

If the light comes too early or too late for the sound, move `light ahead` in `settings › dmx` while the song runs, until it
sits.

## That's it

Save now and then. Lumeton doesn't do that for you yet, and `Ctrl+S` never hurt anybody. All the other keys are under `Help
› Keyboard Shortcuts`.

If something's broken, `Help › Report a Problem`. If something's great, tell me too.

Now wash your hands and go make some light.
