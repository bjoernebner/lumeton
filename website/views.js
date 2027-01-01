'use strict';
/* The views of the app as drawings, so they are sharp at every size. One unit is half a pixel of the app. */
(() => {
  const C = {
    orange: '#ff812a',
    coral: '#ff7f73',
    blue: '#60a7ff',
    cyan: '#02d6f8',
    teal: '#06ead2',
    violet: '#c38aff',
    pink: '#fe74c1',
  };
  const INK = '#eeeeec',
    MUTED = '#b3b4b6',
    FAINT = '#8e9094',
    PANEL = '#1e1f22',
    GROUND = '#18191b',
    DEEP = '#111214',
    LINE = '#45474b',
    DARK = '#121314',
    CONTROL = '#313236';
  const mix = (a, b, share) =>
    '#' +
    [1, 3, 5]
      .map((i) =>
        Math.round(
          parseInt(a.slice(i, i + 2), 16) * share + parseInt(b.slice(i, i + 2), 16) * (1 - share),
        )
          .toString(16)
          .padStart(2, '0'),
      )
      .join('');
  const rect = (x, y, w, h, fill, more = '') =>
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${fill}" ${more}/>`;
  const text = (x, y, words, fill = INK, more = '') =>
    `<text x="${x}" y="${y}" fill="${fill}" ${more}>${words}</text>`;
  const frame = (x, y, w, h, r = 6, color = LINE, more = '') =>
    `<rect x="${x + 1}" y="${y + 1}" width="${w - 2}" height="${h - 2}" rx="${r}" fill="none" stroke="${color}" stroke-width="2" ${more}/>`;
  const half = (x, y, color = MUTED, r = 9) =>
    `<circle cx="${x}" cy="${y}" r="${r}" fill="none" stroke="${color}" stroke-width="2"/><path d="M${x} ${y - r}a${r} ${r} 0 0 0 0 ${2 * r}z" fill="${color}"/>`;
  const three = (x, y, color = MUTED) =>
    [
      [0, -4.5],
      [-4.5, 4],
      [4.5, 4],
    ]
      .map(
        ([a, b]) =>
          `<circle cx="${x + a}" cy="${y + b}" r="5" fill="none" stroke="${color}" stroke-width="2"/>`,
      )
      .join('');
  const loop = (x, y, color) =>
    `<path d="M${x + 1} ${y - 7}A7 7 0 1 0 ${x + 7} ${y + 1}" fill="none" stroke="${color}" stroke-width="3"/><path d="M${x} ${y - 12}l8 5-8 5z" fill="${color}"/>`;
  const down = (x, y) => `<path d="M${x - 8} ${y - 5}h16l-8 9z" fill="${MUTED}"/>`;
  const svg = (w, h, body, label) =>
    `<svg viewBox="0 0 ${w} ${h}" role="img" aria-label="${label}" font-family="Chivo, system-ui, sans-serif" font-size="26" font-weight="500">${body}</svg>`;
  const mono = `font-family="'Chivo Mono', monospace"`;

  const TRACKS = [
    {
      name: 'PARs Dim',
      color: C.orange,
      icon: half,
      clips: ['Slow Breathe', 'Slow Breathe', 'Beat Pulse', 'Big Pulse'],
    },
    {
      name: 'PARs Color',
      color: C.coral,
      icon: three,
      clips: ['Blue', 'Blue', 'Magenta', 'Magenta'],
    },
    { name: 'Heads Dim', color: C.blue, icon: half, clips: ['Off', 'Off', 'On', 'On'] },
    { name: 'Heads Color', color: C.cyan, icon: three, clips: [null, null, 'Cyan', 'White'] },
  ];
  const CUES = ['Calm', 'Groove', 'Drop', 'Peak'];
  const MAP = [
    [1, 1, 1, 0, 0, 1, 0],
    [1, 1, 1, 0, 0, 1, 1],
    [1, 1, 1, 1, 1, 1, 1],
    [1, 1, 1, 1, 1, 1, 1],
  ];
  const PLAN = [
      [1, 0],
      [2, 8],
      [3, 16],
      [0, 24],
    ],
    LOOP = 32;
  const rowY = (row) => 128 + row * 64;

  function perform() {
    let b = rect(0, 0, 2180, 1276, PANEL);
    const width = 332;
    for (const x of [0, 1, 2, 3].map((i) => i * width))
      for (let y = 460; y < 580; y += 16)
        for (let dx = 16; dx < 310; dx += 16)
          b += rect(x + dx - 1.5, y - 1.5, 3, 3, '#fff', 'opacity=".085"');
    TRACKS.forEach(({ name, color, icon, clips }, i) => {
      const x = i * width,
        soft = mix(color, GROUND, 0.9);
      b += rect(x, 0, width - 2, 8, color) + icon(x + 28, 64) + text(x + 52, 73, name);
      if (i) b += rect(x - 2, 0, 2, 586, '#0c0d0e');
      clips.forEach((clip, row) => {
        const y = rowY(row);
        if (!clip) return;
        b +=
          rect(x + 8, y, 314, 56, soft, 'rx="5"') +
          `<g data-off="${row}">${rect(x + 46, y, 2, 56, mix(color, DARK, 0.6))}${loop(x + 28, y + 28, DARK)}</g>`;
        b += `<g data-on="${row}" visibility="hidden">${rect(x + 8, y, 40, 56, DARK, 'rx="5"')}${loop(x + 28, y + 28, color)}<rect data-run="274" x="${x + 48}" y="${y}" width="0" height="56" fill="${mix(color, DARK, 0.68)}"/><rect data-head="${x + 48}" data-wide="274" x="${x + 48}" y="${y}" width="4" height="56" fill="${DARK}"/></g>`;
        b += text(x + 60, y + 37, clip, DARK);
      });
      b += frame(x + 8, 384, 314, 56, 5, LINE, 'stroke-dasharray="8 6"');
      b +=
        rect(x, 612, width - 2, 8, color) +
        (i === 3
          ? `<g data-idle>${rect(x + 16, 633, 16, 16, FAINT)}${text(x + 42, 650, 'stop', FAINT)}</g>`
          : '') +
        `<g${i === 3 ? ' data-busy' : ''}>${rect(x + 8, 622, 100, 38, CONTROL, 'rx="6"')}${rect(x + 16, 633, 16, 16, color)}${text(x + 42, 650, 'stop')}</g>`;
      if (i) b += rect(x - 2, 612, 2, 664, '#0c0d0e');
    });
    for (let row = 0; row < 5; row++) b += rect(0, 122 + row * 64, 1612, 2, '#111213');
    b += `<rect data-picked x="6" y="${rowY(2) - 2}" width="320" height="60" rx="8" fill="none" stroke="#fff" stroke-width="4"/>`;
    b += rect(1324, 0, 2, 586, '#0c0d0e');
    MAP.forEach((line, row) =>
      line.forEach((there, i) => {
        const color = [C.orange, C.coral, C.blue, C.cyan, C.teal, C.violet, C.pink][i],
          at = `x="${1386 + i * 24}" y="${26 + row * 18}" width="20" height="14" rx="3"`;
        b += `<rect ${at} fill="${there ? color : CONTROL}"/><rect data-on="${row}" visibility="hidden" ${at} fill="${INK}"/>`;
      }),
    );
    b += frame(1382, 22, 100, 76, 0, '#fff');
    CUES.forEach((cue, row) => {
      const y = rowY(row);
      b +=
        frame(1334, y, 270, 56) +
        `<path d="M1350 ${y + 22}l10 6-10 6z" fill="${MUTED}"/>` +
        text(1370, y + 37, cue);
    });
    b +=
      frame(1334, 384, 270, 56, 6, LINE, 'stroke-dasharray="8 6"') +
      text(1469, 422, '+', FAINT, 'text-anchor="middle"');
    b +=
      rect(0, 588, 658, 20, CONTROL) +
      rect(0, 610, 1636, 2, LINE) +
      rect(0, 660, 1612, 2, '#0c0d0e');
    b +=
      rect(1326, 612, 286, 8, INK) +
      rect(1334, 622, 200, 38, CONTROL, 'rx="6"') +
      rect(1342, 633, 16, 16, INK) +
      text(1368, 650, 'stop perform');
    [...TRACKS.map((t) => t.color), INK].forEach((color, i) => {
      const x = i * width - (i === 4 ? 2 : 0),
        last = i === 4;
      [
        ['speed', '1x'],
        [last ? 'hue' : 'scale', last ? '0°' : '100%'],
      ].forEach(([name, value], k) => {
        const y = 680 + k * 116,
          cx = x + 64,
          cy = y + 50;
        b +=
          rect(x + 128, y, last ? 142 : 186, 100, GROUND, 'rx="5"') +
          text(x + 136, y + 37, name, MUTED) +
          text(x + 136, y + 79, value);
        b +=
          `<path d="M${cx - 31} ${cy + 31}A44 44 0 1 1 ${cx + 31} ${cy + 31}" fill="none" stroke="${DEEP}" stroke-width="11"/><circle cx="${cx}" cy="${cy}" r="32" fill="${color}"/>` +
          rect(cx - 2.5, cy - 33, 5, 24, DARK) +
          rect(cx - 2, cy - 52, 4, 11, '#fff');
        for (const s of k ? [] : [-1, 1])
          b += `<path d="M${cx + s * 39} ${cy - 15}l${s * 9} -4" stroke="${LINE}" stroke-width="4"/>`;
      });
      b += rect(x + 128, 912, last ? 142 : 186, 348, GROUND, 'rx="5"');
      b += last
        ? half(x + 148, 940) + text(x + 168, 949, 'dim', MUTED)
        : text(x + 136, 949, 'blend', MUTED);
      b += text(x + 136, 991, '100%');
      for (let k = 0; k <= 10; k++) {
        const y = 926 + k * 32.1,
          w = k % 5 ? 8 : 16;
        b += rect(x + 32 - w, y, w, 2, LINE) + rect(x + 96, y, w, 2, LINE);
      }
      b +=
        rect(x + 60, 926, 8, 334, color, 'rx="4"') +
        rect(x + 38, 912, 52, 28, color, 'rx="4"') +
        rect(x + 38, 924, 52, 4, DARK);
      if (!last)
        ['M', 'S', 'B'].forEach((key, k) => {
          b +=
            frame(x + 136 + k * 59, 1212, 51, 40, 5) +
            text(x + 161.5 + k * 59, 1241, key, INK, 'text-anchor="middle"');
        });
    });
    // The inspector of the chosen pad.
    b +=
      rect(1636, 0, 2, 1276, '#0c0d0e') +
      text(1654, 38, 'clip', FAINT) +
      half(1718, 29) +
      text(1742, 38, 'Beat Pulse') +
      `<path d="M2154 22l8 7-8 7" fill="none" stroke="${MUTED}" stroke-width="2.5"/>` +
      rect(1638, 58, 542, 2, '#0c0d0e');
    const field = (x, y, w) => rect(x, y - 24, w, 48, DEEP, 'rx="5"');
    b += [
      ['plays', 100],
      ['on', 160],
      ['play', 220],
      ['length', 280],
      ['fades', 340],
      ['mode', 400],
      ['x', 460],
      ['blend', 586],
      ['Rate', 646],
    ]
      .map(([name, y]) => text(1654, y + 9, name, MUTED))
      .join('');
    b += half(1858, 100) + text(1882, 109, 'Pulse') + half(1858, 160) + text(1882, 169, 'PARs Dim');
    b += field(1846, 220, 310) + loop(1872, 221, INK) + text(1894, 229, 'loop') + down(2133, 220);
    b += field(2000, 280, 156) + text(2144, 289, '4.0.0', INK, `text-anchor="end" ${mono}`);
    b +=
      field(1846, 340, 310) +
      text(1858, 349, 'in', FAINT) +
      text(1990, 349, '0.0.0', INK, `text-anchor="end" ${mono}`) +
      rect(1999, 316, 2, 48, LINE) +
      text(2012, 349, 'out', FAINT) +
      text(2144, 349, '0.0.0', INK, `text-anchor="end" ${mono}`);
    b +=
      field(1846, 400, 310) +
      text(1862, 409, 'override') +
      down(2133, 400) +
      field(1846, 460, 268) +
      text(1862, 469, 'column') +
      down(2091, 460) +
      field(2118, 460, 38) +
      `<path d="M2125 460h20m-7-7l7 7-7 7" fill="none" stroke="${MUTED}" stroke-width="2.5"/>`;
    b += rect(1638, 500, 542, 2, '#0c0d0e') + text(1654, 539, 'parameters', FAINT);
    b +=
      rect(1846, 582, 132, 8, C.orange, 'rx="4"') +
      rect(1972, 572, 12, 28, '#fff', 'rx="2"') +
      field(2000, 586, 114) +
      text(2082, 595, '100', INK, `text-anchor="end" ${mono}`) +
      text(2086, 594, '%', FAINT, 'font-size="20"');
    for (const y of [586, 646])
      b +=
        field(2118, y, 38) +
        `<path d="M2127 ${y + 6}h7l6-12h7" fill="none" stroke="${MUTED}" stroke-width="2.5"/>`;
    b +=
      field(1846, 646, 268) +
      text(1862, 655, '1/4', INK, mono) +
      down(2091, 646) +
      rect(1638, 672, 542, 2, '#0c0d0e') +
      text(1654, 712, 'preview', FAINT);
    b +=
      rect(1966, 684, 202, 38, GROUND, 'rx="6"') +
      rect(1968, 686, 110, 34, CONTROL, 'rx="5"') +
      text(2022, 712, 'monitor', INK, 'text-anchor="middle"') +
      text(2122, 712, 'effect', MUTED, 'text-anchor="middle"') +
      rect(1638, 732, 542, 2, '#0c0d0e');
    b += rect(2158, 62, 20, 468, CONTROL);
    return svg(
      2180,
      1276,
      b,
      'The perform view: colored pads above the mixer, and the light they make',
    );
  }

  /** For the phone: the pads of three tracks, and room for the stage below them. */
  function pads() {
    let b = rect(0, 0, 1180, 1040, PANEL);
    TRACKS.slice(0, 3).forEach(({ name, color, icon, clips }, i) => {
      const x = i * 290,
        soft = mix(color, GROUND, 0.9);
      b +=
        rect(x, 0, 288, 8, color) +
        icon(x + 28, 64) +
        text(x + 52, 73, name) +
        rect(x + 288, 0, 2, 380, '#0c0d0e');
      clips.forEach((clip, row) => {
        const y = rowY(row);
        b +=
          rect(x + 8, y, 272, 56, soft, 'rx="5"') +
          `<g data-off="${row}">${rect(x + 46, y, 2, 56, mix(color, DARK, 0.6))}${loop(x + 28, y + 28, DARK)}</g>`;
        b +=
          `<g data-on="${row}" visibility="hidden">${rect(x + 8, y, 40, 56, DARK, 'rx="5"')}${loop(x + 28, y + 28, color)}<rect data-run="232" x="${x + 48}" y="${y}" width="0" height="56" fill="${mix(color, DARK, 0.68)}"/><rect data-head="${x + 48}" data-wide="232" x="${x + 48}" y="${y}" width="4" height="56" fill="${DARK}"/></g>` +
          text(x + 60, y + 37, clip, DARK);
      });
    });
    for (let row = 0; row < 5; row++) b += rect(0, 122 + row * 64, 1156, 2, '#111213');
    MAP.forEach((line, row) =>
      line.forEach((there, i) => {
        const color = [C.orange, C.coral, C.blue, C.cyan, C.teal, C.violet, C.pink][i],
          at = `x="${930 + i * 24}" y="${26 + row * 18}" width="20" height="14" rx="3"`;
        b += `<rect ${at} fill="${there ? color : CONTROL}"/><rect data-on="${row}" visibility="hidden" ${at} fill="${INK}"/>`;
      }),
    );
    b += frame(926, 22, 76, 76, 0, '#fff');
    CUES.forEach((cue, row) => {
      const y = rowY(row);
      b +=
        frame(878, y, 270, 56) +
        `<path d="M894 ${y + 22}l10 6-10 6z" fill="${MUTED}"/>` +
        text(914, y + 37, cue);
    });
    return svg(1180, 1040, b, 'Colored pads, and the light they make on the stage below');
  }

  function playing(beat) {
    const at = ((beat % LOOP) + LOOP) % LOOP;
    const [row, since] = PLAN.findLast(([, start]) => at >= start);
    return { row, run: (at - since) / 16 };
  }
  const clipsIn = (row) => TRACKS[3].clips[row] !== null;
  function play(root, beat) {
    const { row, run } = playing(beat);
    for (const part of root.querySelectorAll('[data-on]'))
      part.setAttribute('visibility', Number(part.dataset.on) === row ? 'visible' : 'hidden');
    for (const part of root.querySelectorAll('[data-off]'))
      part.setAttribute('visibility', Number(part.dataset.off) === row ? 'hidden' : 'visible');
    const heads = clipsIn(row);
    root.querySelector('[data-busy]')?.setAttribute('visibility', heads ? 'visible' : 'hidden');
    root.querySelector('[data-idle]')?.setAttribute('visibility', heads ? 'hidden' : 'visible');
    for (const part of root.querySelectorAll('[data-run]'))
      part.setAttribute('width', run * Number(part.dataset.run));
    for (const part of root.querySelectorAll('[data-head]'))
      part.setAttribute('x', Number(part.dataset.head) + run * Number(part.dataset.wide));
  }
  function padLight(beat) {
    const { row } = playing(beat),
      c = window.LumetonStage.colors,
      wave = (1 + Math.cos(2 * Math.PI * beat)) / 2;
    return {
      par:
        row < 2
          ? 0.3 + (0.35 * (1 + Math.cos((Math.PI * beat) / 4))) / 2
          : row === 2
            ? 0.15 + 0.85 * wave
            : 0.5 + 0.5 * wave,
      parColor: row < 2 ? c.BLUE : c.MAGENTA,
      head: row < 2 ? 0 : 1,
      headColor: row === 3 ? c.WHITE : c.CYAN,
      bar: row ? 1 : 0,
      barColor: c.CYAN,
      wave: beat / 8,
      step: beat,
    };
  }

  function effect() {
    let b = rect(0, 0, 2096, 752, GROUND);
    for (let x = 384; x < 2096; x += 32)
      for (let y = 64; y < 752; y += 32) b += rect(x - 1.5, y - 1.5, 3, 3, '#fff', 'opacity=".05"');
    b +=
      rect(0, 0, 2096, 58, PANEL) +
      rect(0, 58, 2096, 2, '#0c0d0e') +
      text(16, 38, 'effect', FAINT) +
      half(107, 29) +
      text(132, 38, 'Pulse') +
      rect(0, 60, 366, 692, PANEL) +
      rect(366, 60, 2, 692, '#0c0d0e');
    const box = (y, h) => rect(20, y, 330, h, CONTROL, 'rx="5"');
    b +=
      box(80, 164) +
      box(260, 148) +
      box(424, 108) +
      box(548, 108) +
      rect(38, 94, 294, 40, DEEP, 'rx="5"') +
      rect(137, 96, 96, 36, CONTROL, 'rx="5"');
    b +=
      text(87, 123, 'point', MUTED, 'text-anchor="middle"') +
      text(185, 123, 'line', INK, 'text-anchor="middle"') +
      text(282, 123, 'area', MUTED, 'text-anchor="middle"');
    const label = (y, words) => text(332, y + 9, words, MUTED, 'text-anchor="end"');
    b +=
      label(162, 'X') +
      label(210, 'X index') +
      label(334, 'Phase') +
      label(374, 'Step') +
      label(498, 'level') +
      label(622, 'level');
    const dial = (y) =>
      `<circle cx="50" cy="${y}" r="10" fill="none" stroke="${MUTED}" stroke-width="2.5"/><path d="M50 ${y - 10}v10" stroke="${MUTED}" stroke-width="2.5"/>`;
    b +=
      dial(292) +
      `<path d="M50 292l6 5" stroke="${MUTED}" stroke-width="2.5"/>` +
      dial(456) +
      dial(580) +
      text(74, 301, 'Rate') +
      text(74, 465, 'Size') +
      text(74, 589, 'Spread');
    for (const [y, value] of [
      [336, '1/4'],
      [480, '100'],
      [604, '0'],
    ])
      b +=
        rect(38, y, 128, 36, DEEP, 'rx="5"') +
        text(
          y === 336 ? 154 : 134,
          y + 27,
          value,
          INK,
          `text-anchor="end" ${mono} font-size="24"`,
        ) +
        (y === 336 ? '' : text(139, y + 26, '%', FAINT, 'font-size="20"'));
    b +=
      frame(20, 672, 330, 48, 5, LINE, 'stroke-dasharray="8 6"') +
      text(38, 705, '+ control', MUTED);
    const wire = (d) => `<path d="${d}" fill="none" stroke="${FAINT}" stroke-width="2"/>`;
    b +=
      wire('M352 162c50 0 50 50 90 50h276c30 0 24-30 56-30') +
      wire('M352 334c76 0 60-174 115-174') +
      wire('M352 498h978c40 0 30-294 59-294') +
      wire('M352 622h376c30 0 20-418 46-418');
    b +=
      wire('M711 171c36 0 30-11 63-11') +
      wire('M1018 182c36 0 30-15 63-15') +
      wire('M1326 167c36 0 30 15 63 15') +
      wire('M1633 182c46 0 50 42 95 42');
    const node = (x, h, name, icon, title) =>
      rect(x, 140, 244, h, '#27282c', 'rx="6"') +
      frame(x, 140, 244, h) +
      text(x + 46, 177, name) +
      icon(x + 25, 168) +
      (title ? text(x + 2, 129, title) : '');
    const sum = (x, y) =>
      `<path d="M${x + 9} ${y - 9}l-18 18M${x - 9} ${y - 5}h8M${x - 5} ${y - 9}v8M${x + 1} ${y + 8}h9" stroke="${MUTED}" stroke-width="2.5"/>`;
    const spread = (x, y) =>
      `<circle cx="${x}" cy="${y}" r="3" fill="${MUTED}"/><path d="M${x - 10} ${y - 4}v-6h6M${x + 4} ${y - 10}h6v6M${x + 10} ${y + 4}v6h-6M${x - 4} ${y + 10}h-6v-6" fill="none" stroke="${MUTED}" stroke-width="2.5"/>`;
    const sine = (x, y) =>
      `<path d="M${x - 11} ${y + 1}c4-14 8-14 11 0s7 14 11 0" fill="none" stroke="${MUTED}" stroke-width="2.5"/>`;
    b +=
      node(465, 60, 'Phase Shift', sum, 'Peak on the beat') +
      node(773, 82, 'Spread', spread, 'Phase per light') +
      node(1080, 52, 'Sine', sine) +
      node(1387, 82, 'Mix', sum, 'Dip by Size');
    b +=
      rect(1728, 140, 336, 116, '#27282c', 'rx="6"') +
      rect(1730, 142, 332, 50, PANEL, 'rx="5"') +
      rect(1730, 192, 332, 2, LINE) +
      frame(1728, 140, 336, 116) +
      half(1758, 167) +
      text(1782, 177, 'output') +
      text(1750, 233, 'Level', MUTED);
    const dot = (x, y, r = 7.5) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${MUTED}"/>`,
      hole = (x, y) =>
        `<circle cx="${x}" cy="${y}" r="6" fill="${GROUND}" stroke="${MUTED}" stroke-width="2.5"/>`;
    b +=
      dot(352, 162, 10.5) +
      dot(352, 334, 10.5) +
      dot(352, 498, 10.5) +
      dot(352, 622, 10.5) +
      `<path d="M352 198l12 12-12 12-12-12z" fill="${CONTROL}" stroke="${MUTED}" stroke-width="3"/>` +
      rect(343, 365, 18, 18, CONTROL, `stroke="${MUTED}" stroke-width="3"`);
    b +=
      dot(467, 160) +
      hole(467, 182) +
      dot(711, 171) +
      dot(774, 160) +
      dot(774, 182) +
      dot(774, 204) +
      dot(1018, 182) +
      dot(1081, 167) +
      dot(1326, 167) +
      hole(1389, 160) +
      dot(1389, 182) +
      dot(1389, 204) +
      dot(1633, 182) +
      dot(1728, 224, 10.5);
    b +=
      rect(1930, 76, 134, 48, PANEL, 'rx="6"') +
      text(1945, 109, '64%', MUTED) +
      frame(2007, 81, 52, 38, 5) +
      text(2033, 109, 'fit', INK, 'text-anchor="middle"');
    return svg(
      2096,
      752,
      b,
      'The effect Pulse as a network: a sine makes the lamps breathe on the beat',
    );
  }

  /** The loudness of the song, and behind it fainter the peaks. */
  function drawWave(canvas, { body, peak }) {
    const ratio = devicePixelRatio || 1;
    const width = (canvas.width = Math.round(canvas.clientWidth * ratio));
    const height = (canvas.height = Math.round(canvas.clientHeight * ratio));
    const context = canvas.getContext('2d');
    const middle = height / 2;
    const shape = (values, size, bend, color) => {
      const heights = Array.from({ length: width }, (_, x) => {
        const first = Math.floor((x / width) * values.length);
        const last = Math.max(first + 1, Math.floor(((x + 1) / width) * values.length));
        const loudest = Math.max(...values.slice(first, last));
        return Math.max(ratio / 2, (loudest / 100) ** bend * size * height);
      });
      context.beginPath();
      heights.forEach((h, x) => context.lineTo(x + 0.5, middle - h));
      heights.reverse().forEach((h, x) => context.lineTo(width - x - 0.5, middle + h));
      context.fillStyle = color;
      context.fill();
    };
    shape(peak, 0.45, 0.9, '#4e5055');
    shape(body, 0.4, 1.15, MUTED);
  }
  window.LumetonViews = { perform, pads, play, padLight, effect, drawWave };
})();
