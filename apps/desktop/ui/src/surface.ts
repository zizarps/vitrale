import { Glass, type Pane } from "./glass";

/** Glass of Figma for each kind of element. */
const STYLES = {
  bar: { radius: 36, smoothing: 0, depth: 70, frost: 4, shadow: false, dim: 0 },
  card: { radius: 40, smoothing: 0.6, depth: 40, frost: 10, shadow: true, dim: 0 },
  // A card with a list. Not in Figma: at 65 % white, texts need a darker background.
  panel: { radius: 40, smoothing: 0.6, depth: 40, frost: 10, shadow: true, dim: 0.5 },
} as const;

const TITLE_BAR = 40;

/** Keeps the drawn glass under the elements marked with `data-glass`. */
export class Surface {
  #glass: Glass | undefined;
  #wanted = true;
  #scheduled = false;
  readonly #observer = new ResizeObserver(() => this.schedule());
  readonly #reduced = matchMedia("(prefers-reduced-transparency: reduce)");

  constructor() {
    this.#observer.observe(document.documentElement);
    this.#reduced.addEventListener("change", () => this.#update());
  }

  /** Without transparency nothing is drawn, and CSS gives solid colors. */
  setTransparency(on: boolean): void {
    this.#wanted = on;
    this.#update();
  }

  /** Follows the elements that are now in the page. */
  observe(): void {
    this.#observer.disconnect();
    this.#observer.observe(document.documentElement);
    for (const element of document.querySelectorAll("[data-glass]")) {
      this.#observer.observe(element);
    }
    this.schedule();
  }

  /** Draws in the next frame. Nothing is drawn unless something asks for it. */
  schedule(): void {
    if (this.#scheduled || !this.#glass) return;
    this.#scheduled = true;
    requestAnimationFrame(() => {
      this.#scheduled = false;
      this.#draw();
    });
  }

  #update(): void {
    const on = this.#wanted && !this.#reduced.matches;
    if (on && !this.#glass) {
      try {
        this.#glass = new Glass(this.#canvas());
      } catch (error) {
        console.warn("glass is not available", error);
      }
    } else if (!on) {
      this.#glass?.destroy();
      this.#glass = undefined;
    }
    document.documentElement.classList.toggle("solid", !this.#glass);
    this.schedule();
  }

  #canvas(): HTMLCanvasElement {
    const canvas = document.createElement("canvas");
    canvas.id = "glass";
    canvas.ariaHidden = "true";
    canvas.addEventListener("webglcontextlost", (event) => {
      if (this.#glass?.canvas !== canvas) return;
      // The driver restarted. The new context needs everything again.
      event.preventDefault();
      this.#glass = undefined;
      document.documentElement.classList.add("solid");
      canvas.addEventListener("webglcontextrestored", () => {
        canvas.remove();
        this.#update();
      });
    });
    document.body.prepend(canvas);
    return canvas;
  }

  #draw(): void {
    const panes: Pane[] = [];
    for (const element of document.querySelectorAll<HTMLElement>("[data-glass]")) {
      const kind = element.dataset.glass as keyof typeof STYLES;
      const { x, y, width, height } = element.getBoundingClientRect();
      if (width === 0 || height === 0 || y > innerHeight || y + height < TITLE_BAR) continue;
      panes.push({ x, y, width, height, ...STYLES[kind], clip: [TITLE_BAR, innerHeight] });
    }
    this.#glass?.draw(panes, innerWidth, innerHeight, devicePixelRatio);
  }
}
