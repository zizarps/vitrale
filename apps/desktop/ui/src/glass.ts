import { BACKGROUND, BLUR, COPY, FULL_VERTEX, PANE, PANE_VERTEX } from "./shaders";

/** A piece of glass, in CSS pixels from the top left of the canvas. */
export interface Pane {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
  /** Corner smoothing of Figma, from 0 to 1. */
  smoothing: number;
  /** Values of the Glass effect of Figma. */
  depth: number;
  frost: number;
  shadow: boolean;
  /** Darkens what is behind, from 0 to 1, so that long texts can be read. */
  dim: number;
  /** Top and bottom of the area where it may be drawn. */
  clip?: [number, number];
}

const DISPERSION = 15;

interface Target {
  texture: WebGLTexture;
  buffer: WebGLFramebuffer;
  width: number;
  height: number;
}

class Program {
  readonly #uniforms = new Map<string, WebGLUniformLocation | null>();
  readonly #program: WebGLProgram;

  constructor(
    readonly gl: WebGL2RenderingContext,
    vertex: string,
    fragment: string,
  ) {
    const program = gl.createProgram();
    for (const [type, source] of [
      [gl.VERTEX_SHADER, vertex],
      [gl.FRAGMENT_SHADER, fragment],
    ] as const) {
      const shader = gl.createShader(type);
      if (!shader) throw new Error("shader");
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
      gl.deleteShader(shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      const logs = gl.getAttachedShaders(program)?.map((shader) => gl.getShaderInfoLog(shader));
      throw new Error([gl.getProgramInfoLog(program), ...(logs ?? [])].join("\n"));
    }
    this.#program = program;
  }

  use(uniforms: Record<string, number | number[]>): void {
    const { gl } = this;
    gl.useProgram(this.#program);
    for (const [name, value] of Object.entries(uniforms)) {
      let at = this.#uniforms.get(name);
      if (at === undefined) {
        at = gl.getUniformLocation(this.#program, name);
        this.#uniforms.set(name, at);
      }
      if (typeof value === "number") gl.uniform1f(at, value);
      else if (value.length === 2) gl.uniform2fv(at, value);
      else gl.uniform4fv(at, value);
    }
  }
}

/**
 * Draws the background and the glass over it.
 *
 * The background does not move, so its blurred copies are made once per size.
 * Drawing the glass then only reads them.
 */
export class Glass {
  readonly #gl: WebGL2RenderingContext;
  readonly #background: Program;
  readonly #copy: Program;
  readonly #blur: Program;
  readonly #pane: Program;
  readonly #blurred = new Map<number, Target>();
  #sharp: Target | undefined;
  #image: TexImageSource | undefined;

  /** Throws when the system has no WebGL 2. */
  constructor(readonly canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", {
      alpha: false,
      antialias: false,
      depth: false,
      powerPreference: "low-power",
    });
    if (!gl) throw new Error("WebGL 2 is not available");
    this.#gl = gl;
    this.#background = new Program(gl, FULL_VERTEX, BACKGROUND);
    this.#copy = new Program(gl, FULL_VERTEX, COPY);
    this.#blur = new Program(gl, FULL_VERTEX, BLUR);
    this.#pane = new Program(gl, PANE_VERTEX, PANE);
  }

  /** Uses an image, cut to fill the window, instead of the drawn background. */
  setImage(image: TexImageSource): void {
    this.#image = image;
    this.#release();
  }

  draw(panes: readonly Pane[], width: number, height: number, scale: number): void {
    const { canvas } = this;
    const gl = this.#gl;
    const w = Math.max(1, Math.round(width * scale));
    const h = Math.max(1, Math.round(height * scale));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      this.#release();
    }
    this.#sharp ??= this.#drawBackground(w, h);
    for (const { frost } of panes) this.#blurredFor(frost, scale);

    gl.disable(gl.BLEND);
    this.#pass(this.#copy, {}, this.#sharp, null);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    for (const pane of panes) this.#drawPane(pane, scale);
    gl.disable(gl.SCISSOR_TEST);
  }

  #drawPane(pane: Pane, scale: number): void {
    const gl = this.#gl;
    const { width, height } = this.canvas;
    const blurred = this.#blurredFor(pane.frost, scale);
    const half = [(pane.width * scale) / 2, (pane.height * scale) / 2] as const;
    const shortest = Math.min(...half);
    // The smoothed corner starts earlier and meets the round one on the diagonal.
    const radius = Math.min(pane.radius * scale * (1 + pane.smoothing), shortest);
    const inset = (pane.radius * scale * (1 - Math.SQRT1_2)) / radius;
    const depth = Math.min(pane.depth * scale, shortest);
    const [top, bottom] = pane.clip ?? [0, height / scale];
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, height - Math.round(bottom * scale), width, Math.round((bottom - top) * scale));
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, width, height);
    gl.bindTexture(gl.TEXTURE_2D, blurred.texture);
    this.#pane.use({
      screen: [width, height],
      pane: [pane.x * scale + half[0], pane.y * scale + half[1], ...half],
      margin: pane.shadow ? 56 * scale : 1,
      radius,
      exponent: Math.max(2, Math.LN2 / -Math.log(1 - inset)),
      depth,
      // Refraction 100. On narrow glass the edge shows what is past the middle.
      bend: Math.min(pane.depth * 0.8 * scale, shortest * 1.1),
      dispersion: DISPERSION / 400,
      unit: scale,
      shadow: pane.shadow ? 1 : 0,
      dim: pane.dim,
    });
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  #drawBackground(width: number, height: number): Target {
    const gl = this.#gl;
    const target = this.#target(width, height);
    gl.disable(gl.BLEND);
    if (!this.#image) {
      this.#pass(this.#background, { size: [width, height] }, undefined, target);
      return target;
    }
    const scaled = new OffscreenCanvas(width, height);
    const context = scaled.getContext("2d");
    const image = this.#image as ImageBitmap;
    const factor = Math.max(width / image.width, height / image.height);
    const [w, h] = [image.width * factor, image.height * factor];
    context?.drawImage(image, (width - w) / 2, (height - h) / 2, w, h);
    gl.bindTexture(gl.TEXTURE_2D, target.texture);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, scaled);
    return target;
  }

  #blurredFor(frost: number, scale: number): Target {
    const known = this.#blurred.get(frost);
    if (known || !this.#sharp) return known as Target;
    const gl = this.#gl;
    gl.disable(gl.BLEND);
    gl.disable(gl.SCISSOR_TEST);
    const sigma = Math.max(0.5, frost * 0.5 * scale);
    // Smaller copies are enough for wide blurs, and cost much less.
    let source = this.#sharp;
    const temporary: Target[] = [];
    let factor = 1;
    while (sigma / factor > 2.5) {
      factor *= 2;
      const next = this.#target(
        Math.ceil(this.#sharp.width / factor),
        Math.ceil(this.#sharp.height / factor),
      );
      this.#pass(this.#copy, {}, source, next);
      temporary.push(next);
      source = next;
    }
    const { width, height } = source;
    const across = this.#target(width, height);
    const result = this.#target(width, height);
    this.#pass(this.#blur, { step: [1 / width, 0], sigma: sigma / factor }, source, across);
    this.#pass(this.#blur, { step: [0, 1 / height], sigma: sigma / factor }, across, result);
    for (const target of [...temporary, across]) this.#delete(target);
    this.#blurred.set(frost, result);
    return result;
  }

  #pass(
    program: Program,
    uniforms: Record<string, number | number[]>,
    source: Target | undefined,
    target: Target | null,
  ): void {
    const gl = this.#gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, target?.buffer ?? null);
    gl.viewport(0, 0, target?.width ?? this.canvas.width, target?.height ?? this.canvas.height);
    if (source) gl.bindTexture(gl.TEXTURE_2D, source.texture);
    program.use(uniforms);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  #target(width: number, height: number): Target {
    const gl = this.#gl;
    const texture = gl.createTexture();
    const buffer = gl.createFramebuffer();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, width, height);
    for (const [name, value] of [
      [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
      [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
      [gl.TEXTURE_WRAP_S, gl.MIRRORED_REPEAT],
      [gl.TEXTURE_WRAP_T, gl.MIRRORED_REPEAT],
    ] as const) {
      gl.texParameteri(gl.TEXTURE_2D, name, value);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, buffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    return { texture, buffer, width, height };
  }

  /** Gives back the graphics memory and removes the canvas. */
  destroy(): void {
    this.#gl.getExtension("WEBGL_lose_context")?.loseContext();
    this.canvas.remove();
  }

  #release(): void {
    if (this.#sharp) this.#delete(this.#sharp);
    this.#sharp = undefined;
    for (const target of this.#blurred.values()) this.#delete(target);
    this.#blurred.clear();
  }

  #delete(target: Target): void {
    this.#gl.deleteFramebuffer(target.buffer);
    this.#gl.deleteTexture(target.texture);
  }
}
