'use strict';

/* Draws a stage with its light, as sharp as the screen is. The lamps, the camera and the formulas of the light are
   those of the demo show and the 3D view of the app. All lengths are in meters. */
window.LumetonStage = (() => {
  const WHITE = [1, 1, 1];
  const MAGENTA = [1, 0, 0.917];
  const CYAN = [0, 0.867, 1];
  const BLUE = [0.05, 0.15, 1];

  const PAR = { diameter: 0.2, halfAngle: 13 };
  const HEAD = { diameter: 0.2, halfAngle: 5.35 };
  const CELL = { diameter: 0.0417, halfAngle: 13 };
  const CELLS = 16;
  const CELL_GAP = 0.0625;
  /** A PAR hangs 30 degrees towards the audience. */
  const PAR_DIRECTION = [0, -0.5, -Math.sqrt(0.75)];
  /** How far the heads swing, and how much of a wave stands on their line. */
  const SWING = (21.6 * Math.PI) / 180;
  const SPREAD = 0.75;

  const FLOOR_HALF = [4, 2.5];
  const TRUSS = { y: 2, bottom: 3.9, top: 4.15, step: 0.25, half: 3.75 };
  const OPEN_BEAM = { clear: 7, haze: 10 };
  /** A smaller lens throws a shorter and narrower beam. */
  const FULL_DIAMETER = 0.2;
  const DARK = 0.02;
  const TUBE_SIDES = 64;
  const LEAST_GLOW_PX = 7;
  /** Light is soft, so on a large screen it needs fewer pixels than the lines. */
  const MOST_LIGHT_PIXELS = 1.3e6;
  const GLOW_SHARE = 1 / 8;

  const CAMERA = { far: 15.9258, high: 6.037, tilt: -0.18996, zoom: 2180.1 };

  const numbers = (count) => Array.from({ length: count }, (_, i) => i);
  const pars = (...xs) => xs.map((x) => ({ kind: 'par', at: [x, 2, 3.7] }));
  const heads = (xs, y, z, up) =>
    xs.map((x, place) => ({ kind: 'head', at: [x, y, z], place, up }));
  /** `first` counts the cells below this bar in its column. */
  const bar = (x, y, z, column, first) => ({ kind: 'bar', at: [x, y, z], column, first });

  const STAGES = {
    club: {
      columns: 3,
      rows: CELLS,
      lamps: [
        ...pars(-2.7, -0.9, 0.9, 2.7),
        ...heads([-3.3, -1.1, 1.1, 3.3], 1.8, 0.3, 1),
        ...[-1.8, 0, 1.8].map((x, column) => bar(x, -0.4, 1.45, column, 0)),
      ],
    },
    wedding: {
      columns: 2,
      rows: 2 * CELLS,
      lamps: [
        ...pars(-2.8, -1.4, 0, 1.4, 2.8),
        ...heads([-2.1, -0.7, 0.7, 2.1], 2, 3.7, -1),
        bar(-3.7, 1.6, 1.75, 0, CELLS),
        bar(-3.7, 1.6, 0.7, 0, 0),
        bar(3.7, 1.6, 1.75, 1, CELLS),
        bar(3.7, 1.6, 0.7, 1, 0),
      ],
    },
  };

  /** The light of the song of the page at a beat: every clip from where it starts on the timeline. */
  function songLight(beat) {
    return {
      par: beat >= 68 ? 0.75 + 0.25 * Math.cos(2 * Math.PI * beat) : 0,
      parColor: beat >= 76 ? MAGENTA : WHITE,
      head: beat >= 84 ? 1 : 0,
      headColor: CYAN,
      bar: beat >= 92 ? 1 : 0,
      barColor: CYAN,
      wave: (beat - 84) / 8,
      step: beat - 92,
    };
  }

  const bits = new DataView(new ArrayBuffer(4));
  function bitsOf(value) {
    bits.setFloat32(0, value);
    return bits.getUint32(0);
  }
  function scramble(value) {
    let v = value >>> 0;
    v = Math.imul(v ^ (v >>> 16), 0x7feb352d) >>> 0;
    v = Math.imul(v ^ (v >>> 15), 0x846ca68b) >>> 0;
    return (v ^ (v >>> 16)) >>> 0;
  }
  /** The same random height per step and column as `Random Step` in the app. */
  function randomHeight(step, column) {
    const x = scramble(bitsOf(column));
    const y = scramble(0x9e3779b9);
    const place = scramble(x ^ ((y << 16) | (y >>> 16)));
    return (scramble(scramble(step) ^ place ^ scramble(0)) & 0xffffff) / 0xffffff;
  }

  const along = (from, way, far) => from.map((v, i) => v + way[i] * far);
  const cross = (a, b) => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  function unit(v) {
    const length = Math.hypot(...v);
    return v.map((part) => part / length);
  }

  /** The outer edge of points, in order. */
  function outline(points) {
    const sorted = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    const half = (list) => {
      const edge = [];
      for (const p of list) {
        while (edge.length > 1) {
          const [a, b] = edge.slice(-2);
          if ((b[0] - a[0]) * (p[1] - a[1]) > (b[1] - a[1]) * (p[0] - a[0])) break;
          edge.pop();
        }
        edge.push(p);
      }
      return edge.slice(0, -1);
    };
    return [...half(sorted), ...half([...sorted].reverse())];
  }

  class Stage {
    /**
     * `view(width, height)` says where the axis of the camera stands on the canvas and how large the stage is, in
     * CSS pixels. With `front` the view is straight from the front, as in the preview of the app. Throws in a
     * browser that cannot draw it.
     */
    constructor(canvas, { stage = 'club', view, light = songLight, haze = true }) {
      Object.assign(this, { canvas, stage: STAGES[stage], view, light, haze, beat: 0 });
      this.gl = canvas.getContext('webgl2', { alpha: false, antialias: false });
      if (!this.gl) throw new Error('This browser has no WebGL 2.');
      this.prepare();
      // A phone takes the picture away from a page in the background.
      canvas.addEventListener('webglcontextlost', (event) => event.preventDefault());
      canvas.addEventListener('webglcontextrestored', () => {
        this.prepare();
        this.draw(this.beat);
      });
    }

    prepare() {
      const { gl } = this;
      const addsLight =
        gl.getExtension('EXT_color_buffer_float') ?? gl.getExtension('EXT_color_buffer_half_float');
      if (!addsLight) throw new Error('This browser cannot add up light.');
      this.share = 0;
      this.programs = Object.fromEntries(
        Object.entries(window.LumetonShaders).map(([name, sources]) => [
          name,
          this.program(name, sources),
        ]),
      );
      this.quad = this.buffer([-1, -1, 1, -1, -1, 1, 1, 1]);
      this.tube = this.buffer(
        numbers(TUBE_SIDES + 1).flatMap((i) => [i / TUBE_SIDES, 1, i / TUBE_SIDES, 0]),
      );
      this.changing = gl.createBuffer();
      const picture = () => ({ texture: gl.createTexture(), frame: gl.createFramebuffer() });
      this.lightPicture = picture();
      this.glowPictures = [picture(), picture()];
    }

    program(name, sources) {
      const { gl } = this;
      const program = gl.createProgram();
      sources.forEach((source, i) => {
        const shader = gl.createShader(i ? gl.FRAGMENT_SHADER : gl.VERTEX_SHADER);
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        gl.attachShader(program, shader);
      });
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost())
        throw new Error(`${name}: ${gl.getProgramInfoLog(program)}`);
      return program;
    }

    buffer(data) {
      const { gl } = this;
      const buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.STATIC_DRAW);
      return buffer;
    }

    resize() {
      const { canvas } = this;
      this.ratio = Math.min(devicePixelRatio || 1, 3);
      const width = Math.max(1, Math.round(canvas.clientWidth * this.ratio));
      const height = Math.max(1, Math.round(canvas.clientHeight * this.ratio));
      const share = Math.min(1, Math.sqrt(MOST_LIGHT_PIXELS / (width * height)));
      if (canvas.width === width && canvas.height === height && this.share === share) return;
      canvas.width = width;
      canvas.height = height;
      this.share = share;
      this.size(this.lightPicture, width * share, height * share);
      for (const picture of this.glowPictures)
        this.size(picture, width * GLOW_SHARE, height * GLOW_SHARE);
    }

    size(picture, width, height) {
      const { gl } = this;
      picture.width = Math.ceil(width);
      picture.height = Math.ceil(height);
      gl.bindTexture(gl.TEXTURE_2D, picture.texture);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA16F,
        picture.width,
        picture.height,
        0,
        gl.RGBA,
        gl.HALF_FLOAT,
        null,
      );
      for (const key of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
        gl.texParameteri(gl.TEXTURE_2D, key, gl.LINEAR);
      for (const key of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
        gl.texParameteri(gl.TEXTURE_2D, key, gl.CLAMP_TO_EDGE);
      gl.bindFramebuffer(gl.FRAMEBUFFER, picture.frame);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        picture.texture,
        0,
      );
    }

    /** Sets `camera` for the shaders, and `pixel`, which gives the place and the scale of a point. */
    aim() {
      const { ratio } = this;
      const { width, height } = this.canvas;
      const { front = false, ...view } = this.view(width / ratio, height / ratio);
      const x = view.x * ratio;
      const y = view.y * ratio;
      const left = (2 * x) / width - 1;
      const up = 1 - (2 * y) / height;
      this.front = front;
      if (front) {
        const scale = view.scale * ratio;
        const [w, h] = [(2 * scale) / width, (2 * scale) / height];
        this.eye = [0, -1, 0, 0];
        this.pixel = (p) => [x + p[0] * scale, y - p[2] * scale, scale];
        this.camera = [w, 0, 0, 0, 0, 0, 0, 0, 0, h, 0, 0, left, up, 0, 1];
        return;
      }
      const { far, high, tilt, zoom } = CAMERA;
      const scale = zoom * view.scale * ratio;
      const [c, s] = [Math.cos(tilt), Math.sin(tilt)];
      const [w, h] = [(2 * scale) / width, (2 * scale) / height];
      this.eye = [0, -far, high, 1];
      this.pixel = (p) => {
        const depth = (p[1] + far) * c + (p[2] - high) * s;
        const above = (p[2] - high) * c - (p[1] + far) * s;
        return [x + (scale * p[0]) / depth, y - (scale * above) / depth, scale / depth];
      };
      const depth = far * c - high * s;
      const above = -far * s - high * c;
      // By columns, as WebGL wants it.
      this.camera = [
        ...[w, 0, 0, 0],
        ...[left * c, up * c - h * s, 0, c],
        ...[left * s, up * s + h * c, 0, s],
        ...[left * depth, up * depth + h * above, 0, depth],
      ];
    }

    /** Every lens with its place, its direction and its light. */
    lenses(beat) {
      const { columns, rows, lamps } = this.stage;
      const now = this.light(beat);
      const step = Math.floor(now.step);
      const sinks = 1 - 0.6 * (now.step - step);
      return lamps.flatMap((lamp) => {
        if (lamp.kind === 'par')
          return { ...PAR, at: lamp.at, way: PAR_DIRECTION, level: now.par, color: now.parColor };
        if (lamp.kind === 'head') {
          const phase = now.wave - ((lamp.place + 0.5) / 4) * SPREAD;
          const tilt = now.head ? SWING * Math.sin(2 * Math.PI * phase) : 0;
          const way = [-Math.sin(tilt), 0, lamp.up * Math.cos(tilt)];
          return { ...HEAD, at: lamp.at, way, level: now.head, color: now.headColor };
        }
        const top = sinks * randomHeight(step, (lamp.column + 0.5) / columns);
        const [x, y, z] = lamp.at;
        return numbers(CELLS).map((i) => ({
          ...CELL,
          at: [x, y, z + (i - (CELLS - 1) / 2) * CELL_GAP],
          way: [0, -1, 0],
          level: (lamp.first + i + 0.5) / rows < top ? now.bar : 0,
          color: now.barColor,
        }));
      });
    }

    /** What the shaders need to know about each lit lens. */
    beams(lenses) {
      const { haze } = this;
      const cones = [];
      const mirrored = [];
      const spots = [];
      const glows = [];
      for (const { at, way, diameter, halfAngle, level, color } of lenses) {
        if (level <= DARK) continue;
        const small = diameter < FULL_DIAMETER;
        const face = along(at, way, diameter * 0.625);
        const hitsFloor = way[2] < -DARK;
        const open = haze && !small ? OPEN_BEAM.haze : OPEN_BEAM.clear;
        const length = ((hitsFloor ? face[2] / -way[2] : open) * diameter) / FULL_DIAMETER;
        const radius = Math.tan((halfAngle * Math.PI) / 180) * length;
        const shape = [length, Math.min(radius, diameter / 2), radius];
        const light = [...color, level * 0.95];
        const [x, y, z] = face;
        cones.push(...face, ...way, ...shape, ...light);
        mirrored.push(x, y, -z, way[0], way[1], -way[2], ...shape, ...light);

        if (hitsFloor && !small) {
          // The flatter the beam falls, the longer its spot.
          const long = radius * Math.min(2, 1 / -way[2]);
          const turn = Math.atan2(way[1], way[0]);
          const [c, s] = [Math.cos(turn), Math.sin(turn)];
          const [spotX, spotY] = along(face, way, length);
          spots.push(spotX, spotY, 0.01, c * long, s * long, -s * radius, c * radius);
          spots.push(...color, level);
        }

        const [left, top, scale] = this.pixel(face);
        const wide = (1.2 + 1.33 * level) * (haze && !small ? 1.5 : 1);
        const reach = Math.max(scale * diameter * wide, LEAST_GLOW_PX * this.ratio);
        glows.push(left, top, reach, (scale * diameter) / 2 / reach, ...light);
      }
      return { cones, mirrored, spots, glows };
    }

    /** Chooses a shader, its values and the corners of its shape. */
    use(name, values, shape = this.quad) {
      const { gl } = this;
      const program = this.programs[name];
      gl.useProgram(program);
      for (const [key, value] of Object.entries(values)) {
        const at = gl.getUniformLocation(program, key);
        if (typeof value === 'number') gl.uniform1f(at, value);
        else if (value.length === 16) gl.uniformMatrix4fv(at, false, value);
        else gl[`uniform${value.length}fv`](at, value);
      }
      for (const i of numbers(5)) {
        gl.disableVertexAttribArray(i);
        gl.vertexAttribDivisor(i, 0);
      }
      gl.bindBuffer(gl.ARRAY_BUFFER, shape);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    }

    /** Draws the chosen shape once per row of `data`. `parts` are the sizes of the values in a row. */
    repeat(data, parts, corners = 4) {
      if (data.length === 0) return;
      const { gl } = this;
      const row = parts.reduce((sum, part) => sum + part);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.changing);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.STREAM_DRAW);
      let offset = 0;
      parts.forEach((part, i) => {
        gl.enableVertexAttribArray(i + 1);
        gl.vertexAttribPointer(i + 1, part, gl.FLOAT, false, row * 4, offset * 4);
        gl.vertexAttribDivisor(i + 1, 1);
        offset += part;
      });
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, corners, data.length / row);
    }

    /** Draws into one of the pictures from now on, or onto the canvas. */
    drawInto({ frame = null, width, height }) {
      const { gl } = this;
      gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
      gl.viewport(0, 0, width, height);
    }

    draw(beat) {
      this.beat = beat;
      this.resize();
      this.aim();
      const { gl, canvas } = this;
      const lenses = this.lenses(beat);
      this.drawLight(this.beams(lenses), beat);
      if (this.haze) this.drawGlow();

      this.drawInto({ width: canvas.width, height: canvas.height });
      gl.clearColor(5 / 255, 5 / 255, 6 / 255, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      if (!this.front) {
        this.use('ground', { camera: this.camera, floorHalf: FLOOR_HALF, line: this.ratio });
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      }
      this.drawLamps(lenses);
      this.showLight();
    }

    drawLight({ cones, mirrored, spots, glows }, beat) {
      const { gl, camera, eye, front } = this;
      const size = [this.canvas.width, this.canvas.height];
      this.drawInto(this.lightPicture);
      gl.clearColor(0, 0, 0, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE);
      const drawCones = (data, isMirrored) => {
        const values = { camera, eye, floorHalf: FLOOR_HALF, drift: beat * 0.06 };
        this.use('cone', { ...values, air: Number(this.haze), mirrored: isMirrored }, this.tube);
        this.repeat(data, [3, 3, 3, 4], 2 * (TUBE_SIDES + 1));
      };
      drawCones(cones, 0);
      if (this.haze && !front) drawCones(mirrored, 1);
      if (!front) {
        this.use('spot', { camera });
        this.repeat(spots, [3, 4, 4]);
      }
      this.use('glow', { size });
      this.repeat(glows, [4, 4]);
      gl.disable(gl.BLEND);
    }

    /** What the haze around the beams takes from them: the light again, small and blurred twice. */
    drawGlow() {
      const { gl, lightPicture } = this;
      const [a, b] = this.glowPictures;
      const blur = (from, to, x, y) => {
        this.drawInto(to);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, from.texture);
        this.use('blur', { way: [x / a.width, y / a.height] });
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      };
      blur(lightPicture, a, 1, 0);
      blur(a, b, 0, 1);
      blur(b, a, 2.5, 0);
      blur(a, b, 0, 2.5);
    }

    /** Lays the light over the dark stage. */
    showLight() {
      const { gl } = this;
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_COLOR);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.glowPictures[1].texture);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.lightPicture.texture);
      this.use('show', { air: Number(this.haze) });
      gl.uniform1i(gl.getUniformLocation(this.programs.show, 'glow'), 1);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      gl.disable(gl.BLEND);
    }

    /** The lamps as cylinders with an outline, and what they hang on. */
    drawLamps(lenses) {
      const { gl, eye, front, haze, ratio } = this;
      const size = [this.canvas.width, this.canvas.height];
      const lines = [];
      const faces = [];
      const stroke = (points, color, width) => {
        for (let i = 1; i < points.length; i++) {
          const [a, b] = [points[i - 1], points[i]];
          lines.push(a[0], a[1], b[0], b[1], ...color, width * ratio);
        }
      };

      if (haze && !front) {
        const { y, bottom, top, step, half } = TRUSS;
        const at = (x, z) => this.pixel([x, y, z]);
        const zigzag = numbers(1 + (2 * half) / step).map((i) =>
          at(i * step - half, i % 2 ? top : bottom),
        );
        for (const z of [bottom, top])
          stroke([at(-half, z), at(half, z)], [0.13, 0.135, 0.145], 1.6);
        stroke(zigzag, [0.13, 0.135, 0.145], 1.6);
      }

      for (const { at, way, diameter } of lenses) {
        const small = diameter < FULL_DIAMETER;
        const sides = small ? 14 : 40;
        const x = unit(cross(way, Math.abs(way[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0]));
        const y = cross(way, x);
        const ring = (end) =>
          numbers(sides).map((i) => {
            const turn = (2 * Math.PI * i) / sides;
            const middle = along(at, way, diameter * 0.625 * end);
            const right = along(middle, x, (Math.cos(turn) * diameter) / 2);
            return this.pixel(along(right, y, (Math.sin(turn) * diameter) / 2));
          });
        const lens = ring(1);
        const back = ring(-1);
        const edge = outline([...lens, ...back]);
        const toEye = front ? eye : along(eye, at, -1);
        const facesEye = way.reduce((sum, part, i) => sum + part * toEye[i], 0) > 0;
        const face = facesEye ? lens : back;
        const light = (small ? 0.4 : 0.62) * (haze ? 0.5 : 1);
        for (let i = 2; i < edge.length; i++)
          for (const p of [edge[0], edge[i - 1], edge[i]]) faces.push(p[0], p[1]);
        for (const closed of [edge, face])
          stroke([...closed, closed[0]], [light, light, light], small ? 0.8 : 1.25);
      }

      if (front) {
        const [a, b, c, d] = [
          [-4, 0],
          [-4, 4],
          [4, 4],
          [4, 0],
        ].map(([x, z]) => this.pixel([x, 0, z]));
        stroke([a, b, c, d], [0.27, 0.275, 0.28], 1);
        stroke([a, d], [0.75, 0.75, 0.75], 1.8);
      }

      this.use('fill', { size, ink: [0.094, 0.098, 0.106] });
      gl.bindBuffer(gl.ARRAY_BUFFER, this.changing);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(faces), gl.STREAM_DRAW);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      gl.drawArrays(gl.TRIANGLES, 0, faces.length / 2);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      this.use('line', { size });
      this.repeat(lines, [4, 4]);
      gl.disable(gl.BLEND);
    }
  }

  return { Stage, songLight, colors: { WHITE, MAGENTA, CYAN, BLUE } };
})();
