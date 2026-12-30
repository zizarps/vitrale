const HEAD = `#version 300 es
precision highp float;
`;

/** One triangle that covers the target. */
export const FULL_VERTEX = `${HEAD}
out vec2 uv;
void main() {
  uv = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
  gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}`;

export const COPY = `${HEAD}
in vec2 uv;
out vec4 color;
uniform sampler2D source;
void main() { color = vec4(texture(source, uv).rgb, 1.0); }`;

/** Separable Gaussian. \`step\` is one texel along the direction. */
export const BLUR = `${HEAD}
in vec2 uv;
out vec4 color;
uniform sampler2D source;
uniform vec2 step;
uniform float sigma;
void main() {
  vec3 sum = texture(source, uv).rgb;
  float total = 1.0;
  int radius = int(ceil(sigma * 3.0));
  for (int i = 1; i <= radius; i++) {
    float x = float(i);
    float weight = exp(-0.5 * x * x / (sigma * sigma));
    sum += weight * (texture(source, uv + step * x).rgb + texture(source, uv - step * x).rgb);
    total += 2.0 * weight;
  }
  color = vec4(sum / total, 1.0);
}`;

/** Polished folds lit in violet, blue and pink. */
export const BACKGROUND = `${HEAD}
in vec2 uv;
out vec4 color;
uniform vec2 size;

float glow(float x, float at, float rise, float fall) {
  float d = x - at;
  return d < 0.0 ? exp(-d * d / (rise * rise)) : exp(-d * d / (fall * fall));
}

// The upper edge of each fold.
float ridge(float x, float i) {
  float y = 0.86 - 0.44 * i + 0.40 * x;
  y += (0.13 + 0.05 * i) * sin(x * (2.5 + 0.35 * i) + 1.9 * i + 0.5);
  y += 0.045 * sin(x * 5.3 - 1.3 * i + 0.8);
  return y;
}

void main() {
  vec2 p = vec2((uv.x - 0.5) * size.x / size.y, uv.y);
  float pixel = 1.0 / size.y;
  vec3 c = mix(vec3(0.012, 0.004, 0.035), vec3(0.070, 0.012, 0.200), uv.x * uv.y);

  for (float i = 0.0; i < 3.0; i++) {
    float y = ridge(p.x, i);
    float slope = (ridge(p.x + 0.01, i) - y) / 0.01;
    // How deep inside the fold, across its edge.
    float d = (y - p.y) / sqrt(1.0 + slope * slope);
    // Folds are wider where they face the light.
    float w = 0.75 + 0.55 * sin(p.x * 2.1 + 2.4 * i + 0.6);
    float t = d / w;

    vec3 fold = vec3(0.004, 0.003, 0.010);
    fold += vec3(0.075, 0.022, 0.190) * glow(t, 0.20, 0.10, 0.17);
    fold += vec3(0.060, 0.170, 0.420) * glow(t, 0.135, 0.030, 0.085);
    fold += vec3(0.960, 0.430, 0.480) * glow(t, 0.088, 0.012, 0.030);
    fold += vec3(0.010, 0.140, 0.950) * glow(t, 0.044, 0.010, 0.012) * smoothstep(0.1, 0.9, sin(p.x * 3.0 + i * 1.7));
    fold += vec3(0.900, 0.940, 1.000) * glow(d, 0.020, 0.0022, 0.0030);
    fold += vec3(0.950, 0.970, 1.000) * glow(d, 0.003, 0.0040, 0.0045);
    // A soft shadow over what is behind the fold.
    c *= 1.0 - 0.75 * exp(-max(-d, 0.0) / 0.05);
    c += vec3(0.30, 0.42, 0.80) * 0.5 * exp(-max(-d, 0.0) / 0.006);
    c = mix(c, fold, smoothstep(-pixel, pixel, d));
  }

  // Calmer where most of the text is.
  c *= mix(0.18, 0.55, smoothstep(0.1, 0.95, uv.x * 0.5 + uv.y * 0.5));
  float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
  color = vec4(pow(min(c, 1.0), vec3(1.0 / 2.2)) + (grain - 0.5) / 255.0, 1.0);
}`;

export const PANE_VERTEX = `${HEAD}
uniform vec2 screen;
uniform vec4 pane;    // center and half size, in pixels from the top left
uniform float margin; // room for the shadow
out vec2 at;          // pixels from the center
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
  at = corner * (pane.zw + margin);
  vec2 clip = (pane.xy + at) / screen * 2.0 - 1.0;
  gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
}`;

export const PANE = `${HEAD}
in vec2 at;
out vec4 color;
uniform sampler2D blurred;
uniform vec2 screen;
uniform vec4 pane;
uniform float radius;   // of the corner region, including its smoothing
uniform float exponent; // 2 is a circle, more is a smoother corner
uniform float depth;    // how far from the edge the glass bends
uniform float bend;     // displacement at the edge
uniform float dispersion;
uniform float unit;     // one CSS pixel
uniform float shadow;
uniform float dim;      // darkens what is behind, for long texts

// Distance to the edge, negative inside, and the outward direction.
vec3 edge(vec2 p) {
  vec2 q = abs(p) - pane.zw + radius;
  vec2 s = vec2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
  if (q.x > 0.0 && q.y > 0.0) {
    vec2 k = pow(q, vec2(exponent));
    float len = pow(k.x + k.y, 1.0 / exponent);
    vec2 g = pow(q / len, vec2(exponent - 1.0));
    float scale = length(g);
    return vec3((len - radius) / scale, g / scale * s);
  }
  return q.x > q.y ? vec3(q.x - radius, s.x, 0.0) : vec3(q.y - radius, 0.0, s.y);
}

vec3 behind(vec2 p) {
  vec2 pixel = pane.xy + p;
  return texture(blurred, vec2(pixel.x, screen.y - pixel.y) / screen).rgb;
}

void main() {
  vec3 e = edge(at);
  float inside = clamp(0.5 - e.x, 0.0, 1.0);

  float t = clamp(1.0 + e.x / depth, 0.0, 1.0);
  vec2 shift = -e.yz * bend * t * t * t;
  vec3 c = vec3(
    behind(at + shift * (1.0 + dispersion)).r,
    behind(at + shift).g,
    behind(at + shift * (1.0 - dispersion)).b);
  c = mix(c * (1.0 - dim), vec3(1.0), 0.08);

  // Light from the top left, and what leaves on the opposite side.
  float facing = abs(dot(e.yz, vec2(0.7071)));
  c += 0.05 * facing * smoothstep(-5.0 * unit, 0.0, e.x);

  // Border of one pixel: white 50 %, 0 % and 20 % along the diagonal.
  float along = clamp(0.5 + 0.5 * dot(at / pane.zw, vec2(0.5)), 0.0, 1.0);
  float border = along < 0.5 ? mix(0.5, 0.0, along * 2.0) : mix(0.0, 0.2, along * 2.0 - 1.0);
  c = mix(c, vec3(1.0), border * clamp(e.x + unit + 0.5, 0.0, 1.0));

  float below = edge(at - vec2(0.0, 8.0 * unit)).x / (16.0 * unit);
  float shade = shadow * 0.2 / (1.0 + exp(1.7 * below));
  color = vec4(c * inside, inside + shade * (1.0 - inside));
}`;
