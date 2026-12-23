import { motionAllowed } from "./motion";
import { fadeToward, quietCells, type Area } from "./quietCells";

/**
 * The wall of lights behind every screen. It draws only while something moves:
 * the pointer, the page's own lights, or a ring sent out by an action.
 *
 * Screens steer it from their markup:
 * - `aria-current="page"` in the header: the light hangs from the current tab
 * - `data-lamp`: a light stands behind this element
 * - `data-lit`: the pointer's light settles on this element
 * - `data-crest`: the top edge of a horizon
 * - `data-hush` on the screen: the pointer has no light, because the player is calculating
 *
 * Dots keep away from words and controls by themselves; nothing needs marking for that.
 */

const SPACING = 11;
/** The dots stand only on the pale squares of a chessboard, this many to a side. */
const SQUARE = 5;
const MAX_PIXEL_RATIO = 2;
const WAVE_SECONDS = 1.5;
const POINTER_RADIUS = 230;
const NOTICE_WORDS_MS = 120;
const QUIET_CONTROLS = "button, a.b, input, .c-choice, .c-dock";

const VERTEX = `attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}`;

const FRAGMENT = `precision highp float;
uniform vec2 uSize;uniform float uRatio;
uniform vec3 uGround,uSky,uCore,uDot,uGold,uEdge;
uniform vec4 uMe,uTab,uLamp,uWaveA,uWaveB;uniform vec2 uArc;uniform float uGain;uniform sampler2D uQuiet;uniform vec2 uCells;
float pool(vec2 p,vec2 c,vec2 r){vec2 d=(p-c)/r;return exp(-dot(d,d));}
float ring(vec2 p,vec4 w){
  if(w.z<0.)return 0.;
  float d=distance(p,w.xy)-w.z*920.;
  return exp(-d*d/5200.)*exp(-w.z*2.1);
}
float bayer2(vec2 a){a=floor(a);return fract(a.x*.5+a.y*a.y*.75);}
float bayer4(vec2 a){return bayer2(.5*a)*.25+bayer2(a);}
float bayer8(vec2 a){return bayer4(.5*a)*.25+bayer2(a);}
float horizon(vec2 p){
  float r=max(uSize.x*1.08,980.);
  vec2 c=vec2(uSize.x*.5,uArc.x+r);
  return p.y>c.y?-r:distance(p,c)-r;
}
vec3 lightAt(vec2 p){
  float b=uTab.w*pool(p,uTab.xy,vec2(uTab.z,uTab.z*.52))
    +uLamp.w*pool(p,uLamp.xy,vec2(uLamp.z*1.15,uLamp.z));
  if(uArc.y>.001){
    float s=horizon(p);
    float side=1.-smoothstep(.05,.6,abs(p.x/uSize.x-.5));
    float dawn=s>0.?exp(-s/190.)*mix(.32,1.,side):0.;
    b=mix(b,s>0.?b*.35+dawn:b*.1,uArc.y);
  }
  float wa=ring(p,uWaveA),wb=ring(p,uWaveB);
  float me=uMe.w*pool(p,uMe.xy,vec2(uMe.z))+wa*(1.-uWaveA.w)+wb*(1.-uWaveB.w);
  return vec3(b,me,wa*uWaveA.w+wb*uWaveB.w);
}
void main(){
  vec2 p=vec2(gl_FragCoord.x,uSize.y*uRatio-gl_FragCoord.y)/uRatio;
  vec3 l=lightAt(p);
  // Passing light is mostly dots: words stand on this fill, so it never gets bright because of the pointer.
  float b=clamp(l.x+l.y*.2*(1.-l.x),0.,1.)*uGain;
  vec3 c=mix(uGround,uSky,b*.72);
  c=mix(c,uCore,b*b*.3);
  c=mix(c,uGold,clamp(l.z*uGain,0.,1.)*.12);
  vec2 cell=floor(p/${SPACING}.);
  vec2 at=(cell+.5)*${SPACING}.;
  vec3 d=lightAt(at);
  float t=bayer8(cell);
  float on=clamp(d.x+d.y+d.z,0.,1.);
  float lit=smoothstep(t*.5-.06,t*.5+.3,on);
  vec2 square=floor((cell-floor(uSize.x*.5/${SPACING}.))/${SQUARE}.);
  float pale=mod(square.x+square.y,2.);
  float r=.55+1.5*sqrt(on);
  float dot_=(1.-smoothstep(r-.6,r+.6,distance(p,at)))*lit*pale*texture2D(uQuiet,(cell+.5)/uCells).r;
  c=mix(c,mix(uDot,uGold,clamp(d.z*2.6/(on+.001),0.,1.)),dot_*(.1+.4*on)*uGain);
  if(uArc.y>.001){
    float side=1.-smoothstep(.1,.62,abs(p.x/uSize.x-.5));
    c=mix(c,uEdge,(1.-smoothstep(0.,1.3,abs(horizon(p))))*uArc.y*mix(.12,.95,side));
  }
  float n=fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5453);
  gl_FragColor=vec4(c+(n-.5)/255.,1.);
}`;

interface Wave {
  x: number;
  y: number;
  start: number;
  gold: number;
}

/** Eased values; every one of them follows its target. */
interface Values {
  meX: number;
  meY: number;
  meR: number;
  meW: number;
  tabX: number;
  tabY: number;
  tabR: number;
  tabW: number;
  lampX: number;
  lampY: number;
  lampR: number;
  lampW: number;
  crest: number;
  arc: number;
}

const SPEED: Readonly<Record<keyof Values, number>> = {
  meX: 11,
  meY: 11,
  meR: 8,
  meW: 5,
  tabX: 6.5,
  tabY: 6.5,
  tabR: 5,
  tabW: 5,
  lampX: 6.5,
  lampY: 6.5,
  lampR: 6,
  lampW: 5,
  crest: 4.5,
  arc: 3.6,
};

const KEYS = Object.keys(SPEED) as (keyof Values)[];

type Rgb = [number, number, number];

const COLOURS = [
  ["uGround", "--ground"],
  ["uSky", "--light-sky"],
  ["uCore", "--light-core"],
  ["uDot", "--light-dot"],
  ["uGold", "--light-gold"],
  ["uEdge", "--light-edge"],
] as const;

let active: LightEngine | null = null;

/** Sends a ring of light out from an element. Gold is the player's own act, blue the product's. */
export function pulse(
  from: Element | null | undefined,
  by: "player" | "product" = "product",
): void {
  if (!active || !from) return;
  const box = from.getBoundingClientRect();
  active.wave(box.left + box.width / 2, box.top + box.height / 2, by);
}

/** Tells the wall that the page's own lights may have moved. */
export function relight(): void {
  active?.measure();
}

function readColour(css: string): Rgb {
  const hex = css.trim().replace("#", "");
  const n = Number.parseInt(hex, 16);
  if (hex.length !== 6 || Number.isNaN(n)) return [0, 0, 0];
  return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

/** A lamp behind a large board stays a halo and does not flood the page. */
const LAMP_REACH_PX = 460;

class LightEngine {
  private readonly now: Values = {
    meX: window.innerWidth * 0.5,
    meY: window.innerHeight * 0.3,
    meR: POINTER_RADIUS,
    meW: 0,
    tabX: window.innerWidth * 0.5,
    tabY: 0,
    tabR: 620,
    tabW: 0,
    lampX: window.innerWidth * 0.5,
    lampY: window.innerHeight * 0.5,
    lampR: 300,
    lampW: 0,
    crest: window.innerHeight,
    arc: 0,
  };
  private readonly goal: Values = { ...this.now };
  private waves: Wave[] = [];
  private frame = 0;
  private last = 0;
  private hush = false;
  private placed = false;
  private gain = 1;
  /** Where words and controls stand on the page, and how much each dot may shine because of them. */
  private words: Area[] = [];
  private quiet = new Uint8Array(1).fill(255);
  private quietGoal = this.quiet;
  private columns = 1;
  private rows = 1;
  private quietTop = Number.NaN;
  private resized = false;
  private readonly colours = new Map<string, { now: Rgb; goal: Rgb }>();
  private readonly uniforms = new Map<string, WebGLUniformLocation | null>();
  private readonly stop = new AbortController();
  private readonly watchers: { disconnect(): void }[] = [];

  private readonly canvas: HTMLCanvasElement;
  private readonly gl: WebGLRenderingContext;
  private readonly program: WebGLProgram;
  private readonly buffer: WebGLBuffer | null;
  private readonly texture: WebGLTexture | null;

  constructor(
    canvas: HTMLCanvasElement,
    gl: WebGLRenderingContext,
    program: WebGLProgram,
  ) {
    this.canvas = canvas;
    this.gl = gl;
    this.program = program;
    this.buffer = gl.createBuffer();
    this.texture = gl.createTexture();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 3, -1, -1, 3]),
      gl.STATIC_DRAW,
    );
    gl.useProgram(program);
    const a = gl.getAttribLocation(program, "a");
    gl.enableVertexAttribArray(a);
    gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) {
      gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
    }
    for (const filter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) {
      gl.texParameteri(gl.TEXTURE_2D, filter, gl.NEAREST);
    }
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    this.listen();
    this.paint();
    this.resize();
  }

  private u(name: string): WebGLUniformLocation | null {
    if (!this.uniforms.has(name)) {
      this.uniforms.set(name, this.gl.getUniformLocation(this.program, name));
    }
    return this.uniforms.get(name) ?? null;
  }

  private listen(): void {
    const { signal } = this.stop;
    const passive = { passive: true, signal } as const;
    window.addEventListener("resize", () => this.resize(), { signal });
    window.addEventListener("scroll", () => this.wake(), passive);
    window.addEventListener("pointermove", (e) => this.follow(e), passive);
    document.documentElement.addEventListener(
      "pointerleave",
      () => this.release(),
      { signal },
    );
    document.addEventListener("focusin", (e) => this.settleOn(e.target), {
      signal,
    });
    const scheme = window.matchMedia("(prefers-color-scheme: light)");
    scheme.addEventListener("change", () => this.paint(), { signal });

    const theme = new MutationObserver(() => this.paint());
    theme.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme", "data-motion"],
    });
    const page = new ResizeObserver(() => this.measure());
    page.observe(document.body);
    let pending = 0;
    const text = new MutationObserver(() => {
      if (pending) return;
      pending = window.setTimeout(() => {
        pending = 0;
        if (!signal.aborted && this.findWords()) this.wake();
      }, NOTICE_WORDS_MS);
    });
    text.observe(document.body, {
      subtree: true,
      childList: true,
      characterData: true,
    });
    this.watchers.push(theme, page, text);
  }

  destroy(): void {
    cancelAnimationFrame(this.frame);
    this.stop.abort();
    this.watchers.forEach((w) => w.disconnect());
    this.canvas.dataset.on = "false";
    this.gl.deleteBuffer(this.buffer);
    this.gl.deleteTexture(this.texture);
    this.gl.deleteProgram(this.program);
    if (active === this) active = null;
  }

  wave(x: number, y: number, by: "player" | "product"): void {
    if (!motionAllowed()) return;
    this.waves = [
      ...this.waves.slice(-1),
      { x, y, start: performance.now(), gold: by === "player" ? 1 : 0 },
    ];
    this.wake();
  }

  private follow(e: PointerEvent): void {
    if (e.pointerType !== "mouse" || this.hush || !motionAllowed()) return;
    const lit =
      e.target instanceof Element ? e.target.closest("[data-lit]") : null;
    if (lit) {
      this.aim(lit, e.clientX, e.clientY);
    } else {
      this.goal.meX = e.clientX;
      this.goal.meY = e.clientY;
      this.goal.meR = POINTER_RADIUS;
      this.goal.meW = 0.55;
    }
    this.wake();
  }

  private aim(el: Element, x?: number, y?: number): void {
    const box = el.getBoundingClientRect();
    const cx = box.left + box.width / 2;
    const cy = box.top + box.height / 2;
    const lean = 0.3;
    this.goal.meX = x === undefined ? cx : cx + (x - cx) * lean;
    this.goal.meY = y === undefined ? cy : cy + (y - cy) * lean;
    this.goal.meR = Math.min(
      420,
      Math.max(150, Math.max(box.width, box.height) * 0.72),
    );
    this.goal.meW = 0.7;
  }

  private settleOn(target: EventTarget | null): void {
    if (this.hush || !(target instanceof Element) || !motionAllowed()) return;
    if (!target.matches(":focus-visible")) return;
    const lit = target.closest("[data-lit]");
    if (!lit) return;
    this.aim(lit);
    this.wake();
  }

  private release(): void {
    this.goal.meW = 0;
    this.wake();
  }

  /** Reads where the page's own lights stand. Positions are kept in page coordinates, so scrolling never lags. */
  measure(): void {
    const { goal } = this;
    const top = window.scrollY;
    this.hush = document.querySelector("[data-hush]") !== null;
    if (this.hush) goal.meW = 0;

    const tab = document.querySelector('.abar [aria-current="page"]');
    const tabBox = tab?.getBoundingClientRect();
    const visible = tabBox !== undefined && tabBox.width > 0;
    goal.tabX = visible
      ? tabBox.left + tabBox.width / 2
      : window.innerWidth * 0.5;
    goal.tabY = 0;
    goal.tabR = Math.min(680, window.innerWidth * 0.95);
    goal.tabW = this.hush ? 0.12 : tab ? 0.56 : 0.24;

    const lamp = document.querySelector("[data-lamp]");
    const lampBox = lamp?.getBoundingClientRect();
    if (lampBox && lampBox.width > 0) {
      goal.lampX = lampBox.left + lampBox.width / 2;
      goal.lampY = lampBox.top + lampBox.height / 2 + top;
      goal.lampR = Math.min(
        LAMP_REACH_PX,
        Math.max(lampBox.width, lampBox.height) * 0.86,
      );
      goal.lampW = this.hush ? 0.26 : 0.42;
    } else {
      goal.lampW = 0;
    }

    const crest = document.querySelector("[data-crest]");
    if (crest) goal.crest = crest.getBoundingClientRect().top + top;
    goal.arc = crest ? 1 : 0;

    this.findWords();

    if (!this.placed) {
      this.placed = true;
      Object.assign(this.now, goal, {
        tabW: 0,
        lampW: 0,
        arc: goal.arc,
        crest: goal.crest + (goal.arc ? 90 : 0),
      });
    }
    this.wake();
  }

  /** Finds every line of text and every control on the open wall, in page coordinates. Says whether any moved. */
  private findWords(): boolean {
    const top = window.scrollY;
    const found: Area[] = [];
    const add = (box: DOMRect) => {
      if (box.width < 1 || box.height < 1) return;
      found.push({
        left: box.left,
        top: box.top + top,
        right: box.right,
        bottom: box.bottom + top,
      });
    };
    for (const region of document.querySelectorAll(
      "main, .sb-stage, .sb-bar",
    )) {
      const texts = document.createTreeWalker(region, NodeFilter.SHOW_TEXT);
      const range = document.createRange();
      while (texts.nextNode()) {
        const text = texts.currentNode;
        if (!text.nodeValue?.trim()) continue;
        if (text.parentElement?.closest(".sr-only, .bd")) continue;
        range.selectNodeContents(text);
        for (const line of range.getClientRects()) add(line);
      }
      region
        .querySelectorAll(QUIET_CONTROLS)
        .forEach((control) => add(control.getBoundingClientRect()));
    }
    const same =
      found.length === this.words.length &&
      found.every((area, i) => {
        const before = this.words[i]!;
        return (
          Math.abs(area.left - before.left) < 1 &&
          Math.abs(area.top - before.top) < 1 &&
          Math.abs(area.right - before.right) < 1 &&
          Math.abs(area.bottom - before.bottom) < 1
        );
      });
    if (same) return false;
    this.words = found;
    this.quietTop = Number.NaN;
    return true;
  }

  /** Follows the words while scrolling, and lets dots fade when the words themselves change. */
  private keepClear(step: number): boolean {
    const top = window.scrollY;
    const scrolled = top !== this.quietTop && !Number.isNaN(this.quietTop);
    if (top !== this.quietTop) {
      this.quietGoal = quietCells(
        this.words.map((w) => ({
          ...w,
          top: w.top - top,
          bottom: w.bottom - top,
        })),
        this.columns,
        this.rows,
        SPACING,
      );
      this.quietTop = top;
    }
    if (this.quiet === this.quietGoal) return false;
    let moving = false;
    if (scrolled || step >= 1 || this.resized) {
      this.resized = false;
      this.quiet = this.quietGoal;
    } else {
      this.quiet = this.quiet.map((shine, i) => {
        const goal = this.quietGoal[i] ?? shine;
        const next = fadeToward(shine, goal, step);
        if (next !== goal) moving = true;
        return next;
      });
      if (!moving) this.quiet = this.quietGoal;
    }
    const { gl } = this;
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.LUMINANCE,
      this.columns,
      this.rows,
      0,
      gl.LUMINANCE,
      gl.UNSIGNED_BYTE,
      this.quiet,
    );
    return moving;
  }

  private paint(): void {
    const style = getComputedStyle(document.documentElement);
    for (const [name, token] of COLOURS) {
      const goal = readColour(style.getPropertyValue(token));
      const known = this.colours.get(name);
      if (known) known.goal = goal;
      else this.colours.set(name, { now: goal, goal });
    }
    this.gain = Number(style.getPropertyValue("--light-gain")) || 1;
    this.wake();
  }

  /** Eases the wall into a new theme with the rest of the page. */
  private tint(step: number): boolean {
    let moving = false;
    for (const [name, colour] of this.colours) {
      colour.now = colour.now.map((v, i) => {
        const gap = (colour.goal[i] ?? v) - v;
        if (Math.abs(gap) < 0.002) return colour.goal[i] ?? v;
        moving = true;
        return v + gap * step;
      }) as Rgb;
      this.gl.uniform3fv(this.u(name), colour.now);
    }
    this.gl.uniform1f(this.u("uGain"), this.gain);
    return moving;
  }

  private resize(): void {
    const ratio = Math.min(MAX_PIXEL_RATIO, window.devicePixelRatio || 1);
    const width = this.canvas.clientWidth || window.innerWidth;
    const height = this.canvas.clientHeight || window.innerHeight;
    this.canvas.width = Math.round(width * ratio);
    this.canvas.height = Math.round(height * ratio);
    this.gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    this.gl.uniform2f(this.u("uSize"), width, height);
    this.gl.uniform1f(this.u("uRatio"), ratio);
    this.columns = Math.max(1, Math.ceil(width / SPACING));
    this.rows = Math.max(1, Math.ceil(height / SPACING));
    this.resized = true;
    this.gl.uniform2f(this.u("uCells"), this.columns, this.rows);
    this.quietTop = Number.NaN;
    this.measure();
  }

  private wake(): void {
    if (this.frame) return;
    this.last = 0;
    this.frame = requestAnimationFrame((t) => this.tick(t));
  }

  private tick(time: number): void {
    this.frame = 0;
    const dt = this.last ? Math.min(0.05, (time - this.last) / 1000) : 1 / 60;
    this.last = time;
    const still = !motionAllowed();
    let moving = false;
    for (const key of KEYS) {
      const gap = this.goal[key] - this.now[key];
      const fine = key.endsWith("W") || key === "arc" ? 0.002 : 0.25;
      if (still || Math.abs(gap) < fine) {
        this.now[key] = this.goal[key];
        continue;
      }
      this.now[key] += gap * (1 - Math.exp(-dt * SPEED[key]));
      moving = true;
    }
    if (this.tint(still ? 1 : 1 - Math.exp(-dt * 11))) moving = true;
    if (this.keepClear(still ? 1 : 1 - Math.exp(-dt * 14))) moving = true;
    this.waves = this.waves.filter(
      (w) => (time - w.start) / 1000 < WAVE_SECONDS,
    );
    this.draw(time);
    if (moving || this.waves.length > 0) {
      this.frame = requestAnimationFrame((t) => this.tick(t));
    }
  }

  private draw(time: number): void {
    const { gl, now } = this;
    const top = window.scrollY;
    gl.uniform4f(this.u("uMe"), now.meX, now.meY, now.meR, now.meW);
    gl.uniform4f(this.u("uTab"), now.tabX, now.tabY - top, now.tabR, now.tabW);
    gl.uniform4f(
      this.u("uLamp"),
      now.lampX,
      now.lampY - top,
      now.lampR,
      now.lampW,
    );
    gl.uniform2f(this.u("uArc"), now.crest - top, now.arc);
    for (const [i, name] of ["uWaveA", "uWaveB"].entries()) {
      const w = this.waves[i];
      gl.uniform4f(
        this.u(name),
        w?.x ?? 0,
        w?.y ?? 0,
        w ? Math.max(0, (time - w.start) / 1000) : -1,
        w?.gold ?? 0,
      );
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    this.canvas.dataset.on = "true";
  }
}

function compile(gl: WebGLRenderingContext): WebGLProgram | null {
  const program = gl.createProgram();
  for (const [kind, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, FRAGMENT],
  ] as const) {
    const shader = gl.createShader(kind);
    if (!shader) return null;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (gl.getProgramParameter(program, gl.LINK_STATUS)) return program;
  gl.deleteProgram(program);
  return null;
}

/** Returns a way to switch it off. Without a real GPU the page keeps its painted ground. */
export function mountLight(canvas: HTMLCanvasElement): () => void {
  const root = document.documentElement;
  const stop = new AbortController();
  let engine: LightEngine | null = null;
  const start = () => {
    const gl = canvas.getContext("webgl", {
      alpha: false,
      antialias: false,
      depth: false,
      failIfMajorPerformanceCaveat: true,
      powerPreference: "low-power",
    });
    const program = gl && !gl.isContextLost() ? compile(gl) : null;
    if (!gl || !program) {
      root.dataset.light = "painted";
      return;
    }
    delete root.dataset.light;
    engine = new LightEngine(canvas, gl, program);
    active = engine;
  };
  // Phones take the graphics away from a page in the background. Without preventDefault they never give it back.
  canvas.addEventListener(
    "webglcontextlost",
    (event) => {
      event.preventDefault();
      engine?.destroy();
      engine = null;
      root.dataset.light = "painted";
    },
    { signal: stop.signal },
  );
  canvas.addEventListener("webglcontextrestored", start, {
    signal: stop.signal,
  });
  start();
  return () => {
    stop.abort();
    engine?.destroy();
  };
}
