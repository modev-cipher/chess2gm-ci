import {
  useId,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import { ModeArt } from "../features/settings/SettingsArt";
import { nextDrillsTabIndex } from "../features/study/studyPrefs";
import { ASSISTANCE_MODES, MODE_ABOUT, modeLabel } from "../lib/format";
import {
  HANDLE_RE,
  readPlayerHandle,
  type GamePlatform,
} from "../lib/playerHandle";
import type { AssistanceMode } from "../lib/router";
import { useTheme, type ThemeMode } from "../lib/theme";
import { useMoreCue } from "../lib/useMoreCue";
import { swapOnPress } from "../lib/transition";
import { NextIcon, PlayIcon } from "./Icons";

type DataAttributes = Partial<Record<`data-${string}`, string>>;

/* ---------- Switch: on or off, takes effect at once ---------- */

export function Switch({
  checked,
  onChange,
  label,
  disabled = false,
  ...data
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  disabled?: boolean;
} & DataAttributes) {
  return (
    <button
      type="button"
      role="switch"
      className="c-switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      {...data}
    >
      <i aria-hidden="true" />
    </button>
  );
}

/* ---------- Choice: one short value out of a few ---------- */

export interface ChoiceOption<T> {
  value: T;
  label: string;
  icon?: ReactNode;
  testId?: string;
}

export function Choice<T extends string | number | null>({
  label,
  options,
  value,
  onChange,
  disabled = false,
  fill = false,
}: {
  label: string;
  options: readonly ChoiceOption<T>[];
  value: T | undefined;
  onChange: (next: T) => void;
  disabled?: boolean;
  fill?: boolean;
}) {
  const at = options.findIndex((option) => option.value === value);
  return (
    <div
      className={fill ? "c-choice is-fill" : "c-choice"}
      role="group"
      aria-label={label}
      style={
        { "--c-n": options.length, "--c-at": Math.max(0, at) } as CSSProperties
      }
    >
      {at >= 0 ? <span className="c-thumb" aria-hidden="true" /> : null}
      {options.map((option) => (
        <button
          key={String(option.value)}
          type="button"
          aria-pressed={option.value === value}
          disabled={disabled}
          data-testid={option.testId}
          onClick={() => onChange(option.value)}
        >
          {option.icon}
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function SideChoice({
  value,
  onChange,
}: {
  value: "w" | "b";
  onChange: (next: "w" | "b") => void;
}) {
  return (
    <Choice
      label="Repertoire side"
      value={value}
      onChange={onChange}
      options={[
        {
          value: "w",
          label: "White",
          icon: <img src="/pieces/hall/wK.svg" alt="" />,
        },
        {
          value: "b",
          label: "Black",
          icon: <img src="/pieces/hall/bK.svg" alt="" />,
        },
      ]}
    />
  );
}

const THEME_OPTIONS: readonly ChoiceOption<ThemeMode>[] = [
  { value: "system", label: "System" },
  { value: "dark", label: "Dark" },
  { value: "light", label: "Light" },
];

export function ThemeChoice({ fill = false }: { fill?: boolean }) {
  const [theme, setTheme] = useTheme();
  return (
    <Choice
      label="Theme"
      value={theme}
      onChange={setTheme}
      options={THEME_OPTIONS}
      fill={fill}
    />
  );
}

/* ---------- Views and tabs: a line under the current word ---------- */

export interface ViewOption<T extends string> {
  value: T;
  label: string;
  count?: number | null;
  testId?: string;
}

/** Switches what the page below shows. */
export function ViewSwitch<T extends string>({
  label,
  options,
  value,
  onChange,
  testId,
}: {
  label: string;
  options: readonly ViewOption<T>[];
  value: T;
  onChange: (next: T) => void;
  testId?: string;
}) {
  return (
    <div
      className="c-views"
      role="group"
      aria-label={label}
      data-testid={testId}
    >
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          aria-pressed={option.value === value}
          data-on={option.value === value}
          data-testid={option.testId}
          onClick={(event) => swapOnPress(event, () => onChange(option.value))}
        >
          {option.label}
          {option.count ? <sup>{option.count}</sup> : null}
        </button>
      ))}
    </div>
  );
}

export interface TabOption<T extends string> {
  id: T;
  label: string;
  count?: number | null;
}

/** The same line, for real tab panels, with arrow-key movement between them. */
export function Tabs<T extends string>({
  label,
  tabs,
  active,
  onSelect,
  idPrefix,
  testIdPrefix,
}: {
  label: string;
  tabs: readonly TabOption<T>[];
  active: T;
  onSelect: (id: T) => void;
  idPrefix: string;
  testIdPrefix: string;
}) {
  const handleKeyDown = (event: KeyboardEvent, index: number) => {
    const next = nextDrillsTabIndex(index, event.key, tabs.length);
    if (next === null) return;
    event.preventDefault();
    const tab = tabs[next]!;
    onSelect(tab.id);
    document.getElementById(`${idPrefix}-tab-${tab.id}`)?.focus();
  };

  const row = useRef<HTMLDivElement>(null);
  useMoreCue(row);

  return (
    <div
      ref={row}
      className="c-views c-tabs"
      role="tablist"
      aria-label={label}
      data-testid={`${testIdPrefix}-tabs`}
    >
      {tabs.map((tab, index) => (
        <button
          key={tab.id}
          type="button"
          role="tab"
          id={`${idPrefix}-tab-${tab.id}`}
          data-testid={`${testIdPrefix}-tab-${tab.id}`}
          data-on={tab.id === active}
          aria-selected={tab.id === active}
          aria-controls={`${idPrefix}-panel-${tab.id}`}
          tabIndex={tab.id === active ? 0 : -1}
          onClick={(event) => swapOnPress(event, () => onSelect(tab.id))}
          onKeyDown={(event) => handleKeyDown(event, index)}
        >
          {tab.label}
          {tab.count ? <sup>{tab.count}</sup> : null}
        </button>
      ))}
    </div>
  );
}

/* ---------- Pips: a small number you fill in ---------- */

export function PipPicker({
  label,
  max,
  value,
  onChange,
  unit,
  disabled = false,
  testIdPrefix,
}: {
  label: string;
  max: number;
  value: number;
  onChange: (next: number) => void;
  unit: (n: number) => string;
  disabled?: boolean;
  testIdPrefix: string;
}) {
  return (
    <div className="c-pips" role="group" aria-label={label}>
      <div>
        {Array.from({ length: max }, (_, i) => i + 1).map((n) => (
          <button
            key={n}
            type="button"
            className={n <= value ? "on" : undefined}
            aria-label={unit(n)}
            aria-pressed={n === value}
            data-testid={`${testIdPrefix}-${n}`}
            disabled={disabled}
            onClick={() => onChange(n)}
          >
            <i aria-hidden="true" />
          </button>
        ))}
      </div>
      <output>{value > 0 ? unit(value) : "Paused"}</output>
    </div>
  );
}

/* ---------- Mode: how much the board helps ---------- */

export function ModeLevel({ mode }: { mode: AssistanceMode }) {
  const level = ASSISTANCE_MODES.indexOf(mode) + 1;
  return (
    <span className="c-level" aria-hidden="true">
      {[1, 2, 3].map((n) => (
        <i key={n} className={n <= level ? "on" : undefined} />
      ))}
    </span>
  );
}

/** The three modes in the open, with a line saying what the chosen one does. */
export function ModeChoice({
  value,
  onChange,
  label,
}: {
  value: AssistanceMode;
  onChange: (mode: AssistanceMode) => void;
  label: string;
}) {
  return (
    <div className="c-modes">
      <Choice
        label={label}
        value={value}
        onChange={onChange}
        options={ASSISTANCE_MODES.map((mode) => ({
          value: mode,
          label: modeLabel(mode),
        }))}
        fill
      />
      <p>{MODE_ABOUT[value]}</p>
    </div>
  );
}

/** The three modes side by side, for screens where choosing one is the point. */
export function ModeTiles({
  value,
  onChange,
}: {
  value: AssistanceMode;
  onChange: (mode: AssistanceMode) => void;
}) {
  return (
    <div className="c-tiles" role="group" aria-label="Assistance mode">
      {ASSISTANCE_MODES.map((mode) => (
        <button
          key={mode}
          type="button"
          className="c-tile"
          data-lit
          aria-pressed={mode === value}
          onClick={() => onChange(mode)}
        >
          <span className="c-pic">
            <ModeArt mode={mode} />
          </span>
          <b>{modeLabel(mode)}</b>
          <small>{MODE_ABOUT[mode]}</small>
        </button>
      ))}
    </div>
  );
}

/* ---------- Start: the one thing to do next ---------- */

export function StartButton({
  children,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" className="c-start" data-lit {...rest}>
      <PlayIcon />
      {children}
    </button>
  );
}

/* ---------- Import: one field for a username or a pasted profile link ---------- */

/** Our own mark for each site: the board colours its players know. Neither site's logo is used. */
function SiteBoard({ board }: { board: "tan" | "leaf" }) {
  return (
    <span
      className="c-site"
      data-board-type="flat"
      data-board={board}
      aria-hidden="true"
    />
  );
}

export const PLATFORM_OPTIONS: readonly ChoiceOption<GamePlatform>[] = [
  { value: "LICHESS", label: "Lichess", icon: <SiteBoard board="tan" /> },
  {
    value: "CHESS_COM",
    label: "Chess.com",
    icon: <SiteBoard board="leaf" />,
  },
];

export function ImportField({
  platform,
  onPlatform,
  handle,
  onHandle,
  onSubmit,
  busy = false,
  locked = false,
  submitLabel = "Import games",
  busyLabel = "Importing…",
  inputId,
  children,
}: {
  platform: GamePlatform;
  onPlatform: (next: GamePlatform) => void;
  handle: string;
  onHandle: (next: string) => void;
  onSubmit: () => void;
  busy?: boolean;
  locked?: boolean;
  submitLabel?: string;
  busyLabel?: string;
  inputId?: string;
  children?: ReactNode;
}) {
  const errorId = useId();
  const input = useRef<HTMLInputElement>(null);
  const trimmed = handle.trim();
  const invalid = trimmed.length > 0 && !HANDLE_RE.test(trimmed);
  const [touched, setTouched] = useState(false);
  const showError = invalid && touched;
  return (
    <form
      className="c-import"
      onSubmit={(event) => {
        event.preventDefault();
        setTouched(true);
        if (busy || locked) return;
        if (!trimmed || invalid) {
          input.current?.focus();
          return;
        }
        onSubmit();
      }}
    >
      <div className="c-dock is-field">
        <Choice
          label="Platform"
          options={PLATFORM_OPTIONS}
          value={platform}
          onChange={onPlatform}
          disabled={busy || locked}
        />
        <input
          ref={input}
          id={inputId}
          type="text"
          aria-label="Username"
          placeholder="Username or profile link"
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          value={handle}
          disabled={busy || locked}
          aria-invalid={showError}
          aria-describedby={showError ? errorId : undefined}
          onBlur={() => setTouched(true)}
          onChange={(event) => {
            const read = readPlayerHandle(event.target.value);
            if (read.platform) {
              onPlatform(read.platform);
              onHandle(read.handle);
            } else {
              onHandle(event.target.value.replace(/^\s*@/, ""));
            }
          }}
        />
        <button
          type="submit"
          className="c-start"
          data-lit
          disabled={busy || locked}
        >
          {busy ? busyLabel : submitLabel}
          <NextIcon />
        </button>
      </div>
      {showError ? (
        <p id={errorId} className="c-err" role="alert">
          Use 2 to 30 letters, numbers, - or _.
        </p>
      ) : null}
      {children}
    </form>
  );
}
