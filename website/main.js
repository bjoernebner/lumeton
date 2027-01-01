'use strict';

const { bpm, from, to, marker, tracks, wave } = window.SONG;
const { Stage, songLight } = window.LumetonStage;
const { perform, pads, effect, play: playPads, padLight, drawWave } = window.LumetonViews;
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

function drawTimeline() {
  const bars = (to - from) / BEATS_PER_BAR;
  const timeline = find('.timeline');
  timeline.style.setProperty('--bars', bars);
  // The stage and the keys above the timeline stand on its height.
  find('.song-view').style.setProperty('--tracks', tracks.length);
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
const sound = find('.sound');
const steps = [...document.querySelectorAll('.step')];
let playing = false;
/** Where the page stood when the song began. */
let playedAt = 0;
/** The place in the song, in seconds. */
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
  sound.muted = !playing || !hears();
  sound.volume = loudness() * Math.min(1, (performance.now() - playingSince) / FADE_IN_MS);
}

function show(beat) {
  songStage?.follow(beat);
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
/** Just before the sound counts as ended and starts over. */
const end = secondsOf(to - from) - 0.05;

function followScroll(passed) {
  if (scrollY > way() + innerHeight) return;
  const wanted = Math.min(1, Math.max(0, scrollY / way())) * end;
  // The wheel jumps in steps; the song glides after it.
  const gap = wanted - place;
  place = Math.abs(gap) < 0.004 ? wanted : place + gap * (1 - Math.exp(-passed / 70));
  show(from + (place * bpm) / 60);
}

function followSound(passed) {
  applySound();
  // The clock of the sound runs in steps, so the light runs on its own and only leans on it.
  place += passed / 1000;
  const behind = sound.currentTime - place;
  place += Math.abs(behind) > 0.12 ? behind : 0.08 * behind;
  show(from + (place * bpm) / 60);
  if (place >= end) stop();
}

function frame(now) {
  if (playing) followSound(now - lastFrame);
  else followScroll(now - lastFrame);
  lastFrame = now;
  followPads(now);
  requestAnimationFrame(frame);
}

function play() {
  if (place >= end - 0.2) place = 0;
  sound.currentTime = place;
  playing = true;
  playingSince = performance.now();
  applySound();
  playedAt = scrollY;
  view.classList.add('is-playing');
  // The browser may refuse to play sound.
  sound.play().catch(stop);
}

function halt() {
  playing = false;
  sound.pause();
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

/** The camera stands on this point of a picture that is 1920 wide and 924 high, and the lamps hang 255 below its top. */
const AXIS = { x: 1286, y: 419, width: 1920, height: 924 };
const LAMPS = 255;
/** Here the truss above them begins. */
const TRUSS = 222;
/** Here the light on the floor ends. */
const LIGHT_END = 850;
const isUpright = () => innerWidth <= innerHeight;

/** In the lower right corner, as wide as `scale` makes it. */
const inTheCorner = (width, height, scale) => ({
  x: width - (AXIS.width - AXIS.x) * scale,
  y: height - (AXIS.height - AXIS.y) * scale,
  scale,
});

/** Draws a stage whenever it is in view and has changed. Without WebGL a picture takes its place. */
function stageOn(canvas, options) {
  let stage;
  try {
    stage = new Stage(canvas, options);
  } catch (error) {
    console.warn(error);
    if (!canvas.dataset.still) return null;
    const still = new Image();
    still.src = canvas.dataset.still;
    still.alt = canvas.getAttribute('aria-label') ?? '';
    still.className = canvas.className;
    canvas.replaceWith(still);
    return null;
  }
  let beat = options.beat ?? 0;
  let inView = false;
  let isDrawn = false;
  const draw = () => {
    if (!inView || isDrawn) return;
    isDrawn = true;
    stage.draw(beat);
  };
  new IntersectionObserver(
    ([entry]) => {
      inView = entry.isIntersecting;
      draw();
    },
    { rootMargin: '25%' },
  ).observe(canvas);
  new ResizeObserver(() => {
    isDrawn = false;
    draw();
  }).observe(canvas);
  return {
    follow(next) {
      if (next === beat && isDrawn) return;
      beat = next;
      isDrawn = false;
      draw();
    },
  };
}

function drawSongStage() {
  const canvas = find('.stage-light');
  /** Upright, the truss hangs below the words and the light ends above the keys, on a phone of any size. */
  const upright = (width, height) => {
    const top = canvas.getBoundingClientRect().top;
    const ends = [...document.querySelectorAll('.step p')].map(
      (p) => p.getBoundingClientRect().bottom,
    );
    const words = Math.max(...ends) - top;
    const keys = find('.transport').getBoundingClientRect().top - top - 12;
    canvas.style.setProperty('--words', `${words}px`);
    const scale = Math.min((width * 1.52) / AXIS.width, (keys - words - 14) / (LIGHT_END - TRUSS));
    return { x: width / 2, y: keys - (LIGHT_END - AXIS.y) * scale, scale };
  };
  return stageOn(canvas, {
    beat: from,
    view(width, height) {
      if (isUpright()) return upright(width, height);
      // The stage fills the view, but its lamps always hang clear of the menu.
      const menu = innerHeight <= 480 ? 58 : 120;
      const wide = innerHeight <= 480 ? width * 0.76 : Math.max(width, height * 2.074);
      const scale = Math.min(wide / AXIS.width, (height - menu) / (AXIS.height - LAMPS));
      return inTheCorner(width, height, scale);
    },
  });
}

/** One moment of the song on two stages: the heads spread, and the bars at the sides stay low. */
function drawRooms() {
  const since = 164;
  for (const canvas of document.querySelectorAll('[data-stage]'))
    stageOn(canvas, {
      stage: canvas.dataset.stage,
      beat: 206.05,
      light: (beat) => ({ ...songLight(beat), wave: (beat - since) / 8, step: beat - since }),
      view: (width) => ({ x: width / 2, y: 0.2332 * width, scale: (1.0894 * width) / 1600 }),
    });
}

function drawEnd() {
  stageOn(find('.end-light'), {
    beat: 92.1,
    view(width, height) {
      if (!isUpright())
        return inTheCorner(width, height, Math.max(width / AXIS.width, height / AXIS.height));
      const scale = (width * 1.52) / AXIS.width;
      return { ...inTheCorner(width, height, scale), x: width / 2 };
    },
  });
}

/** The view `perform` and its light. The phone shows only the pads and the stage. */
function playInView() {
  const views = [
    { root: find('[data-view=perform]'), drawing: perform(), axis: 0.716, scale: 0.1086 },
    { root: find('[data-view=pads]'), drawing: pads(), axis: 0.4975, scale: 0.1089 },
  ];
  const stands = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const inView = new Set();
  for (const view of views) {
    const { root, drawing, axis, scale } = view;
    root.insertAdjacentHTML('afterbegin', drawing);
    view.stage = stageOn(root.querySelector('canvas'), {
      beat: 12,
      light: padLight,
      haze: false,
      view: (width) => ({ front: true, x: width / 2, y: axis * width, scale: scale * width }),
    });
    view.follow = (beat) => {
      playPads(root, beat);
      view.stage?.follow(beat);
    };
    view.follow(12);
    if (stands) continue;
    new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) inView.add(view);
      else inView.delete(view);
    }).observe(root);
  }
  return (now) => {
    for (const view of inView) view.follow((now / 60_000) * bpm);
  };
}

const waveCanvas = find('.wave canvas');
new ResizeObserver(() => drawWave(waveCanvas, wave)).observe(waveCanvas);
find('[data-view=effect]').innerHTML = effect();
drawTimeline();
const songStage = drawSongStage();
drawRooms();
drawEnd();
const followPads = playInView();
requestAnimationFrame(frame);
