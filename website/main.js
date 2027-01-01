'use strict';

/** Recorded together with the film, so the timeline always fits it. */
const { bpm, from, to, marker, tracks, peaks } = window.SONG;
const BEATS_PER_BAR = 4;
const secondsOf = (beats) => (beats * 60) / bpm;
/** Where a beat stands across the timeline. */
const share = (beat) => (beat - from) / (to - from);
const find = (selector) => document.querySelector(selector);

function element(className, text = '') {
  const made = document.createElement('div');
  made.className = className;
  made.textContent = text;
  return made;
}

/** Everything that appears at a beat. */
const appearing = [];

/** One column per peak, up and down from the middle. */
function drawWave() {
  const top = peaks.map((peak, x) => `V${50 - peak * 0.42}H${x + 1}`);
  const bottom = peaks.map((peak, x) => `V${50 + peak * 0.42}H${x}`).reverse();
  find('.wave svg').setAttribute('viewBox', `0 0 ${peaks.length} 100`);
  find('.wave path').setAttribute('d', `M0 50${top.join('')}${bottom.join('')}z`);
}

function drawTimeline() {
  const bars = (to - from) / BEATS_PER_BAR;
  const timeline = find('.timeline');
  timeline.style.setProperty('--bars', bars);
  // The stage and the keys above the timeline stand on its height.
  find('.song-view').style.setProperty('--tracks', tracks.length);
  drawWave();
  for (let bar = 0; bar < bars; bar++) {
    const beat = from + bar * BEATS_PER_BAR;
    const mark = element('bar', beat / BEATS_PER_BAR + 1);
    mark.style.left = `${share(beat) * 100}%`;
    if (beat === marker.beat) mark.append(element('marker', marker.name));
    find('.ruler').append(mark);
  }
  for (const { name, color, at, clip } of tracks) {
    const lane = element('lane');
    const block = element('clip', clip);
    const head = element('name', name);
    for (const part of [lane, head]) part.style.setProperty('--track', color);
    block.style.left = `${share(at) * 100}%`;
    lane.append(block);
    find('.lanes').append(lane);
    find('.names').append(head);
    appearing.push({ at, parts: [block, head] });
  }
}

const song = find('.song');
const view = find('.song-view');
const film = find('.stage-film');
const steps = [...document.querySelectorAll('.step')];
let playing = false;
/** Where the page stood when the song began. */
let playedAt = 0;
/** The place in the song, in seconds. While the page scrolls the film follows it, never the other way
 *  round: a film that seeks reports times before and after the wanted one. */
let place = 0;
let lastFrame = 0;
const muteKey = find('[data-mute]');
const volume = find('[data-volume]');
/** The song fades in over this time. */
const FADE_IN_MS = 1200;
let playingSince = 0;

const hears = () => muteKey.getAttribute('aria-pressed') === 'true';
/** The square makes the steps of the slider sound even. */
const loudness = () => (volume.value / 100) ** 2;

function applySound() {
  film.muted = !playing || !hears();
  film.volume = loudness() * Math.min(1, (performance.now() - playingSince) / FADE_IN_MS);
}

function show(beat) {
  find('.playhead').style.left = `${share(beat) * 100}%`;
  const whole = Math.floor(beat);
  const sixteenth = Math.floor((beat - whole) * 4);
  find('.readout').textContent =
    `${Math.floor(whole / BEATS_PER_BAR) + 1}.${(whole % BEATS_PER_BAR) + 1}.${sixteenth + 1}`;
  for (const { at, parts } of appearing)
    for (const part of parts) part.classList.toggle('is-in', beat >= at);
  const current = steps.findLast((step) => beat >= Number(step.dataset.beat ?? from));
  for (const step of steps) step.classList.toggle('is-on', step === current);
}

/** How far the page scrolls while the song stays in view. */
const way = () => song.offsetHeight - view.offsetHeight;
/** The last frame, just before the film counts as ended and starts over. */
const end = secondsOf(to - from) - 0.05;

function followScroll(passed) {
  if (scrollY > way() + innerHeight) return;
  const wanted = Math.min(1, Math.max(0, scrollY / way())) * end;
  // The wheel jumps in steps; the song glides after it.
  const gap = wanted - place;
  place = Math.abs(gap) < 0.004 ? wanted : place + gap * (1 - Math.exp(-passed / 70));
  show(from + (place * bpm) / 60);
  // A new seek would cancel one that still runs.
  const loaded = film.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA;
  if (loaded && !film.seeking && Math.abs(place - film.currentTime) > 0.015)
    film.currentTime = place;
}

function followFilm() {
  applySound();
  place = Math.max(place, film.currentTime);
  show(from + (place * bpm) / 60);
  if (place >= end) stop();
}

function frame(now) {
  if (playing) followFilm();
  else followScroll(now - lastFrame);
  lastFrame = now;
  requestAnimationFrame(frame);
}

function play() {
  if (place >= end - 0.2) place = 0;
  film.currentTime = place;
  playing = true;
  playingSince = performance.now();
  applySound();
  playedAt = scrollY;
  view.classList.add('is-playing');
  // The browser may refuse to play sound.
  film.play().catch(stop);
}

function halt() {
  playing = false;
  film.pause();
  applySound();
  view.classList.remove('is-playing');
}

function stop() {
  if (!playing) return;
  halt();
  // Only now: a page that scrolls along in every frame would tremble.
  scrollTo({ top: Math.min(1, place / end) * way(), behavior: 'instant' });
}

find('[data-play]').addEventListener('click', () => (playing ? stop() : play()));
// A link or the scrollbar has moved the page away: it stays where the visitor went.
addEventListener('scroll', () => {
  if (playing && Math.abs(scrollY - playedAt) > 2) halt();
});
// A hand on the page takes over from the song.
const takeOver = (event) => {
  if (!event.target.closest('.transport')) stop();
};
addEventListener('wheel', takeOver, { passive: true });
addEventListener('touchmove', takeOver, { passive: true });

muteKey.addEventListener('click', () => {
  if (!hears() && volume.value === '0') volume.value = 50;
  muteKey.setAttribute('aria-pressed', String(!hears()));
});
volume.addEventListener('input', () =>
  muteKey.setAttribute('aria-pressed', String(volume.value !== '0')),
);
const SCROLL_KEYS = ['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' '];
addEventListener('keydown', (event) => {
  const { key, target } = event;
  if (event.ctrlKey || event.altKey || event.metaKey) return;
  // A button hears its own Space, the slider hears all the others.
  if (key === ' ' ? target.matches('button') : target === volume) return;
  if (key === ' ' && scrollY <= way() && (playing || target === document.body)) {
    event.preventDefault();
    if (playing) stop();
    else play();
  } else if (SCROLL_KEYS.includes(key)) stop();
});

function playInView() {
  const loops = document.querySelectorAll('[data-loop]');
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
    for (const loop of loops) loop.controls = true;
    return;
  }
  const watcher = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      if (!isIntersecting) target.pause();
      else
        target.play().catch((error) => {
          // Leaving the film before it has loaded also ends here.
          if (error.name === 'NotAllowedError') target.controls = true;
        });
    }
  });
  for (const loop of loops) watcher.observe(loop);
}

drawTimeline();
playInView();
requestAnimationFrame(frame);
