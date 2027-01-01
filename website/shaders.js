'use strict';

/* The light of a stage for WebGL 2. Beams write amounts of light that add up, and `show` brings the sum to the
   screen. The formulas are those of the 3D view of the app, `air` adds haze to them. */
window.LumetonShaders = (() => {
  const common = `#version 300 es
precision highp float;

vec3 toLight(vec3 c) {
  return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c));
}
vec3 toScreen(vec3 c) {
  return mix(c * 12.92, 1.055 * pow(max(c, 0.0), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c));
}
/* A full light turns white where it is strongest. */
vec3 hotCore(vec3 hue, float level, float depth) {
  return mix(hue, vec3(1.0), 0.5 * smoothstep(0.5, 1.0, level) * depth);
}
/* From pixels of the canvas, counted from the top left. */
vec4 fromPixels(vec2 at, vec2 size) {
  return vec4(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0, 0.0, 1.0);
}
`;

  /** A beam as an open tube. `side` holds the turn around it, and 1 at the lens or 0 at the end. */
  const cone = [
    `${common}
uniform mat4 camera;
uniform vec4 eye;
layout(location = 0) in vec2 side;
layout(location = 1) in vec3 lens;
layout(location = 2) in vec3 direction;
layout(location = 3) in vec3 shape; // length, radius at the lens, radius at the end
layout(location = 4) in vec4 light;
out vec3 normal, toEye, place;
out float along;
flat out vec4 lit;

void main() {
  float turn = side.x * 6.2831853;
  vec3 x = normalize(cross(direction, abs(direction.z) < 0.9 ? vec3(0, 0, 1) : vec3(1, 0, 0)));
  vec3 outward = x * cos(turn) + cross(direction, x) * sin(turn);
  along = side.y;
  place = lens + direction * shape.x * (1.0 - along) + outward * mix(shape.z, shape.y, along);
  normal = outward * shape.x - direction * (shape.z - shape.y);
  // Seen straight from the front, every point looks along one direction.
  toEye = eye.w > 0.5 ? eye.xyz - place : eye.xyz;
  lit = light;
  gl_Position = camera * vec4(place, 1.0);
}`,
    `${common}
uniform vec4 eye;
uniform vec2 floorHalf;
uniform float air, mirrored, drift;
in vec3 normal, toEye, place;
in float along;
flat in vec4 lit;
out vec4 color;

float random(vec3 p) {
  p = fract(p * 0.3183099 + 0.1) * 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float noise(vec3 p) {
  vec3 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  vec2 o = vec2(0, 1);
  return mix(
    mix(mix(random(i), random(i + o.yxx), f.x), mix(random(i + o.xyx), random(i + o.yyx), f.x), f.y),
    mix(mix(random(i + o.xxy), random(i + o.yxy), f.x), mix(random(i + o.xyy), random(i + o.yyy), f.x), f.y),
    f.z);
}

void main() {
  // The floor hides what is below it, and only there the mirrored beams can be seen.
  if (mirrored > 0.5 ? place.z > 0.0 : place.z < 0.0) discard;
  float t = clamp(along, 0.0, 1.0);
  float faceOn = min(1.0, abs(dot(normalize(normal), normalize(toEye))));
  float strength;
  if (air > 0.5) {
    vec3 at = vec3(place.xy, abs(place.z));
    float cloud = 0.55 * noise(at * vec3(0.8, 0.8, 1.0) + vec3(drift, 0.0, -0.6 * drift))
      + 0.45 * noise(at * 2.3 + vec3(-1.7 * drift, 0.0, drift));
    strength = pow(faceOn, 1.5) * mix(0.34, 1.0, pow(t, 1.6)) * smoothstep(0.0, 0.45, t)
      * mix(0.72, 1.25, smoothstep(0.1, 0.9, cloud));
  } else {
    strength = mix(0.12, 1.0, pow(faceOn, 0.8)) * mix(0.5, 1.0, t) * smoothstep(0.0, 0.3, t)
      * smoothstep(0.0, 0.35, faceOn);
  }
  if (mirrored > 0.5) {
    vec2 onFloor = mix(eye.xy, place.xy, eye.z / (eye.z - place.z));
    if (any(greaterThan(abs(onFloor), floorHalf))) discard;
    strength *= 0.3 * exp(1.1 * place.z);
  }
  float core = pow(t, 5.0) * pow(faceOn, 3.0);
  // The view meets two walls, so each adds half the light.
  color = vec4(0.5 * toLight(min(vec3(1.0), hotCore(lit.rgb, lit.a / 0.95, core) * lit.a * strength)), 1.0);
}`,
  ];

  /** The light where a beam meets the floor. `axes` are the two half axes of its ellipse. */
  const spot = [
    `${common}
uniform mat4 camera;
layout(location = 0) in vec2 corner;
layout(location = 1) in vec3 middle;
layout(location = 2) in vec4 axes;
layout(location = 3) in vec4 light;
out vec2 disc;
flat out vec4 lit;

void main() {
  disc = corner;
  lit = light;
  gl_Position = camera * vec4(middle.xy + axes.xy * corner.x + axes.zw * corner.y, middle.z, 1.0);
}`,
    `${common}
in vec2 disc;
flat in vec4 lit;
out vec4 color;

void main() {
  float r = length(disc);
  float fade = r < 0.55 ? mix(1.0, 0.55, r / 0.55) : 0.55 * max(0.0, 1.0 - r) / 0.45;
  color = vec4(toLight(lit.rgb * lit.a * fade), 1.0);
}`,
  ];

  /** The lens filled with light, and the glow around it. */
  const glow = [
    `${common}
uniform vec2 size;
layout(location = 0) in vec2 corner;
layout(location = 1) in vec4 at; // the middle, the radius, and the radius of the lens as a share of it
layout(location = 2) in vec4 light;
out vec2 disc;
flat out vec4 lit;
flat out float lens;

void main() {
  disc = corner;
  lit = light;
  lens = at.w;
  gl_Position = fromPixels(at.xy + corner * at.z, size);
}`,
    `${common}
in vec2 disc;
flat in vec4 lit;
flat in float lens;
out vec4 color;

void main() {
  float r = length(disc);
  float ring = max(0.0, 1.0 - r) / (1.0 - lens);
  float edge = fwidth(r);
  float shine = mix(1.0, 0.6 * ring * ring, smoothstep(lens - edge, lens + edge, r));
  float core = 1.0 - smoothstep(0.0, 1.3 * lens, r);
  color = vec4(toLight(hotCore(lit.rgb, lit.a, core) * lit.a * shine), 1.0);
}`,
  ];

  const ground = [
    `${common}
uniform mat4 camera;
uniform vec2 floorHalf;
layout(location = 0) in vec2 corner;
out vec2 place;

void main() {
  place = corner * floorHalf;
  gl_Position = camera * vec4(place, 0.0, 1.0);
}`,
    `${common}
uniform vec2 floorHalf;
uniform float line;
in vec2 place;
out vec4 color;

void main() {
  // One line per meter, and the edge.
  vec2 meter = vec2(place.x, place.y + 0.5), pixel = fwidth(place);
  vec2 toLine = abs(fract(meter - 0.5) - 0.5) / pixel, toEdge = (floorHalf - abs(place)) / pixel;
  float grid = 1.0 - clamp(min(toLine.x, toLine.y) - 0.5 * line + 0.5, 0.0, 1.0);
  float edge = 1.0 - clamp(min(toEdge.x, toEdge.y) - line + 0.5, 0.0, 1.0);
  color = vec4(mix(mix(vec3(0.048, 0.050, 0.053), vec3(0.068, 0.071, 0.075), grid), vec3(0.092, 0.096, 0.1), edge), 1.0);
}`,
  ];

  /** `ends` are both ends of a line, `ink` is its color and width, all in pixels. */
  const line = [
    `${common}
uniform vec2 size;
layout(location = 0) in vec2 corner;
layout(location = 1) in vec4 ends;
layout(location = 2) in vec4 ink;
out vec2 at;
flat out vec4 from, paint;

void main() {
  vec2 way = ends.zw - ends.xy;
  float distance = max(length(way), 0.0001), reach = ink.w + 1.0;
  way /= distance;
  at = 0.5 * (ends.xy + ends.zw) + way * corner.x * (0.5 * distance + reach) + vec2(-way.y, way.x) * corner.y * reach;
  from = ends;
  paint = ink;
  gl_Position = fromPixels(at, size);
}`,
    `${common}
in vec2 at;
flat in vec4 from, paint;
out vec4 color;

void main() {
  vec2 way = from.zw - from.xy, here = at - from.xy;
  float nearest = clamp(dot(here, way) / max(dot(way, way), 1e-6), 0.0, 1.0);
  float cover = clamp(0.5 * paint.w + 0.5 - length(here - way * nearest), 0.0, 1.0);
  color = vec4(paint.rgb * cover, cover);
}`,
  ];

  const fill = [
    `${common}
uniform vec2 size;
layout(location = 0) in vec2 at;

void main() {
  gl_Position = fromPixels(at, size);
}`,
    `${common}
uniform vec3 ink;
out vec4 color;

void main() {
  color = vec4(ink, 1.0);
}`,
  ];

  const picture = `${common}
layout(location = 0) in vec2 corner;
out vec2 at;

void main() {
  at = 0.5 * corner + 0.5;
  gl_Position = vec4(corner, 0.0, 1.0);
}`;

  const blur = [
    picture,
    `${common}
uniform sampler2D source;
uniform vec2 way;
in vec2 at;
out vec4 color;

void main() {
  vec3 sum = vec3(0.0);
  float weights = 0.0;
  for (int i = -12; i <= 12; i++) {
    float weight = exp(-float(i * i) / 60.0);
    sum += min(texture(source, at + way * float(i)).rgb, vec3(1.5)) * weight;
    weights += weight;
  }
  color = vec4(sum / weights, 1.0);
}`,
  ];

  /** More light than the screen can show is dimmed as a whole, so it keeps its hue. */
  const show = [
    picture,
    `${common}
uniform sampler2D source, glow;
uniform float air;
in vec2 at;
out vec4 color;

void main() {
  vec3 light = texture(source, at).rgb + 0.55 * air * texture(glow, at).rgb;
  float most = max(light.r, max(light.g, light.b));
  if (most <= 0.0) discard;
  float shown = min(most, 0.6) + 0.4 * (1.0 - exp(-max(0.0, most - 0.6) / 0.4));
  // A little noise, because soft dark light shows steps.
  float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
  color = vec4(max(vec3(0.0), toScreen(light * shown / most) + noise / 255.0), 1.0);
}`,
  ];

  return { cone, spot, glow, ground, line, fill, blur, show };
})();
