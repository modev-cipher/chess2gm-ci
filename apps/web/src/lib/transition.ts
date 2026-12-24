import { flushSync } from "react-dom";
import { relight } from "./light";
import { motionAllowed } from "./motion";

/** How long the old screen stays up while the new one fetches what it needs. */
const PATIENCE_MS = 260;

export type NavKind = "page" | "open" | "leave";

function isBusy(): boolean {
  return document.querySelector('.scr [aria-busy="true"]') !== null;
}

function notBusy(signal: AbortSignal): Promise<void> {
  if (!isBusy()) return Promise.resolve();
  return new Promise((resolve) => {
    const watch = new MutationObserver(() => {
      if (isBusy()) return;
      watch.disconnect();
      resolve();
    });
    watch.observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["aria-busy"],
    });
    signal.addEventListener("abort", () => watch.disconnect());
  });
}

async function piecesDrawn(): Promise<void> {
  const images = Array.from(
    document.querySelectorAll<HTMLImageElement>(".scr .bd img"),
  ).filter((img) => !img.complete);
  await Promise.allSettled(images.map((img) => img.decode()));
}

async function settled(): Promise<void> {
  const wait = new AbortController();
  let timer = 0;
  await Promise.race([
    notBusy(wait.signal).then(piecesDrawn),
    new Promise((resolve) => {
      timer = window.setTimeout(resolve, PATIENCE_MS);
    }),
  ]);
  window.clearTimeout(timer);
  wait.abort();
}

let running: ViewTransition | null = null;

const CONTROLS = "a[href], button, input, select, textarea, label, summary";
const SAME_SPOT_PX = 10;

/**
 * While screens move, the browser shows pictures of them and every press lands
 * on the picture. So a press ends the move at once and is passed on to the
 * control that is really there.
 */
function answerPresses(transition: ViewTransition): () => void {
  const onDown = (down: PointerEvent) => {
    if (down.button !== 0) return;
    transition.skipTransition();
    // The click comes after the move has ended, so it is dropped by the next press or a cancelled one.
    const press = new AbortController();
    for (const over of ["pointerdown", "pointercancel"]) {
      window.addEventListener(over, () => press.abort(), {
        capture: true,
        once: true,
        signal: press.signal,
      });
    }
    window.addEventListener(
      "click",
      (click) => {
        press.abort();
        const moved = Math.hypot(
          click.clientX - down.clientX,
          click.clientY - down.clientY,
        );
        if (click.target !== document.documentElement || moved > SAME_SPOT_PX) {
          return;
        }
        document
          .elementFromPoint(click.clientX, click.clientY)
          ?.closest<HTMLElement>(CONTROLS)
          ?.click();
      },
      { capture: true, once: true, signal: press.signal },
    );
  };
  window.addEventListener("pointerdown", onDown, { capture: true });
  return () =>
    window.removeEventListener("pointerdown", onDown, { capture: true });
}

function track(transition: ViewTransition, after?: () => void): void {
  running = transition;
  const release = answerPresses(transition);
  transition.ready.catch(() => undefined);
  transition.updateCallbackDone.catch(() => undefined);
  void transition.finished
    .catch(() => undefined)
    .then(() => {
      release();
      after?.();
      if (running !== transition) return;
      running = null;
      const root = document.documentElement;
      delete root.dataset.nav;
      root.style.removeProperty("--left-x");
      root.style.removeProperty("--left-y");
    });
}

function content(): Element | null {
  return document.querySelector(".scr main, .sb-stage");
}

/** The board a player leaves Today by, so it can grow into the real one. */
function sourceBoard(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".tb-board");
}

function canMove(): boolean {
  return (
    typeof document.startViewTransition === "function" &&
    document.visibilityState !== "hidden" &&
    motionAllowed()
  );
}

/** Cross-fades the element marked `data-part` while the rest of the screen stays put. Resolves once the change is made. */
export async function swapPart(update: () => void): Promise<void> {
  if (!canMove() || running) {
    update();
    return;
  }
  document.documentElement.dataset.nav = "part";
  const transition = document.startViewTransition(() => {
    flushSync(update);
    relight();
  });
  track(transition);
  await transition.updateCallbackDone.catch(() => undefined);
}

/** For tabs: a press moves, a key press answers at once. */
export function swapOnPress(
  event: { detail: number },
  update: () => void,
): void {
  if (event.detail === 0) update();
  else void swapPart(update);
}

/** For a change that touches the whole page at once, such as the theme. */
export function crossFade(update: () => void): void {
  if (!canMove()) {
    update();
    return;
  }
  running?.skipTransition();
  document.documentElement.dataset.nav = "theme";
  track(document.startViewTransition(update));
}

/** Counts screen changes. One that is still settling when the next begins must not scroll it. */
let change = 0;

/** How long a page may take to grow as tall as it was. */
const GROW_MS = 5000;

let letGo: () => void = () => undefined;

/** A height on the page, the id of the part to show, or null to leave the page where it is. */
export type Place = number | string | null;

let placed = true;
let goal: Place = 0;

/** False while a new screen still stands at the old one's height. */
export function hasPlace(): boolean {
  return placed;
}

/**
 * Scrolls to where a screen should stand. Content that arrives late can leave
 * the page too short at first, so it holds on until the place exists or the
 * player takes over.
 */
function standAt(to: Place): void {
  letGo();
  goal = to;
  const place = () => {
    if (to === null) return true;
    if (typeof to === "string") {
      const part = document.getElementById(to);
      part?.scrollIntoView({ behavior: "instant" });
      if (part && !part.hasAttribute("tabindex")) part.tabIndex = -1;
      part?.focus({ preventScroll: true });
      return part !== null;
    }
    window.scrollTo({ top: to, behavior: "instant" });
    return window.scrollY >= to - 1;
  };
  placed = place();
  if (placed) return;
  if (typeof to === "string") window.scrollTo({ top: 0, behavior: "instant" });
  const stop = new AbortController();
  const again = () => {
    if (place()) letGo();
  };
  const grown = new MutationObserver(again);
  const sized = new ResizeObserver(again);
  const timer = window.setTimeout(() => letGo(), GROW_MS);
  letGo = () => {
    stop.abort();
    grown.disconnect();
    sized.disconnect();
    window.clearTimeout(timer);
    placed = true;
    letGo = () => undefined;
  };
  for (const act of ["wheel", "touchstart", "pointerdown", "keydown"]) {
    window.addEventListener(act, () => letGo(), {
      capture: true,
      passive: true,
      signal: stop.signal,
    });
  }
  grown.observe(document.body, { subtree: true, childList: true });
  sized.observe(document.body);
}

/** Takes over where the page stands after a redirect, without a move. */
export function settleAt(to: Place): void {
  if (to === null && placed) {
    requestAnimationFrame(relight);
    return;
  }
  const mine = ++change;
  const place = to === null && !placed ? goal : to;
  letGo();
  placed = false;
  requestAnimationFrame(() => {
    if (mine !== change) return;
    standAt(place);
    relight();
  });
}

/**
 * Shows a screen without moving it: the browser has drawn the swipe itself, or
 * only the address changed.
 */
export function showScreen(update: () => void, scrollTo: Place): void {
  change += 1;
  letGo();
  running?.skipTransition();
  flushSync(update);
  standAt(scrollTo);
  relight();
  void settled().then(relight);
}

/**
 * Swaps one screen for another in a single move, once the next one is ready to
 * be seen. `scrollTo` is where the next screen should stand.
 */
export function swapScreen(
  kind: NavKind,
  update: () => void,
  scrollTo: Place = 0,
): void {
  const mine = ++change;
  letGo();
  placed = false;
  goal = scrollTo;
  if (!canMove()) {
    update();
    requestAnimationFrame(() => {
      if (mine !== change) return;
      standAt(scrollTo);
      relight();
    });
    return;
  }
  running?.skipTransition();
  const root = document.documentElement;
  const source = kind === "open" ? sourceBoard() : null;
  if (source) source.style.viewTransitionName = "board";
  root.dataset.nav = kind;
  const from = content()?.getBoundingClientRect();
  const transition = document.startViewTransition(async () => {
    flushSync(update);
    await settled();
    if (mine !== change) return;
    standAt(scrollTo);
    const to = content()?.getBoundingClientRect();
    if (from && to) {
      root.style.setProperty("--left-x", `${from.left - to.left}px`);
      root.style.setProperty("--left-y", `${from.top - to.top}px`);
    }
    relight();
  });
  track(transition, () => {
    if (source) source.style.viewTransitionName = "";
  });
}
