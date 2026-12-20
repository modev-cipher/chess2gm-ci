import type { PreferencesPort } from "./preferences";

export interface FeedbackPort {
  moveEntered(): void;
  actionConfirmed(): void;
}

export interface NarrationPort {
  speak(text: string): void;
  stop(): void;
  isMuted(): boolean;
  setMuted(muted: boolean): void;
}

export class NullNarrationAdapter implements NarrationPort {
  private muted = true;

  speak(_text: string): void {
    this.stop();
  }

  stop(): void {}

  isMuted(): boolean {
    return this.muted;
  }

  setMuted(muted: boolean): void {
    this.muted = muted;
    if (muted) {
      this.stop();
    }
  }
}

export class SilentFeedbackAdapter implements FeedbackPort {
  moveEntered(): void {}
  actionConfirmed(): void {}
}

export interface WebFeedbackOptions {
  readonly preferences?: PreferencesPort;
  readonly isReducedMotion?: () => boolean;
  readonly playTone?: () => void;
  readonly vibrate?: (durationMs: number) => void;
}

function defaultReducedMotion(): boolean {
  try {
    if (
      typeof window === "undefined" ||
      typeof window.matchMedia !== "function"
    ) {
      return false;
    }
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  } catch {
    return false;
  }
}

function defaultVibrate(durationMs: number): void {
  try {
    if (
      typeof navigator !== "undefined" &&
      typeof navigator.vibrate === "function"
    ) {
      navigator.vibrate(durationMs);
    }
  } catch {
    // Vibration failures are ignored silently.
  }
}

export class WebFeedbackAdapter implements FeedbackPort {
  private readonly preferences: PreferencesPort | undefined;
  private readonly isReducedMotion: () => boolean;
  private readonly playToneOverride: (() => void) | undefined;
  private readonly vibrateFn: (durationMs: number) => void;
  private audioContext: AudioContext | null = null;

  constructor(options: WebFeedbackOptions = {}) {
    this.preferences = options.preferences;
    this.isReducedMotion = options.isReducedMotion ?? defaultReducedMotion;
    this.playToneOverride = options.playTone;
    this.vibrateFn = options.vibrate ?? defaultVibrate;
  }

  private isSoundEnabled(): boolean {
    return this.preferences?.get<boolean>("soundEnabled") ?? false;
  }

  private isHapticsEnabled(): boolean {
    return this.preferences?.get<boolean>("hapticsEnabled") ?? true;
  }

  private playNeutralClick(): void {
    if (this.playToneOverride) {
      try {
        this.playToneOverride();
      } catch {
        // Ignore tone playback failures.
      }
      return;
    }

    try {
      if (typeof window === "undefined") return;
      const AudioCtx =
        window.AudioContext ??
        (window as unknown as { webkitAudioContext?: typeof AudioContext })
          .webkitAudioContext;
      if (!AudioCtx) return;

      if (!this.audioContext) {
        this.audioContext = new AudioCtx();
      }
      const ctx = this.audioContext;
      if (ctx.state === "suspended") {
        void ctx.resume().catch(() => {});
      }

      const now = ctx.currentTime;
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(520, now);
      gain.gain.setValueAtTime(0.035, now);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.018);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now);
      osc.stop(now + 0.02);
    } catch {
      // Autoplay restrictions or missing Web Audio must fail silently.
    }
  }

  private emitNeutralCue(): void {
    if (this.isSoundEnabled()) {
      this.playNeutralClick();
    }
    if (this.isHapticsEnabled() && !this.isReducedMotion()) {
      this.vibrateFn(10);
    }
  }

  moveEntered(): void {
    this.emitNeutralCue();
  }

  actionConfirmed(): void {
    this.emitNeutralCue();
  }
}
