import { useEffect, useRef } from "react";
import { Veil } from "../../components/Presence";

const FOCUSABLE_SELECTOR = [
  "a[href]",
  "button:not([disabled])",
  'input:not([disabled]):not([type="hidden"])',
  "select:not([disabled])",
  "textarea:not([disabled])",
  '[tabindex]:not([tabindex="-1"])',
].join(", ");

interface ShortcutItem {
  readonly keys: readonly string[];
  readonly label: string;
}

interface ShortcutGroup {
  readonly heading: string;
  readonly items: readonly ShortcutItem[];
}

export function ShortcutSheet({
  open,
  isMac,
  onClose,
}: {
  open: boolean;
  isMac: boolean;
  onClose: () => void;
}) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const returnFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) {
      const prev = returnFocusRef.current;
      returnFocusRef.current = null;
      if (prev && prev.isConnected) {
        prev.focus();
      }
      return;
    }

    if (
      returnFocusRef.current === null &&
      document.activeElement instanceof HTMLElement &&
      !dialogRef.current?.contains(document.activeElement)
    ) {
      returnFocusRef.current = document.activeElement;
    }
    closeRef.current?.focus();

    function handleKeyDown(e: KeyboardEvent) {
      if (e.key !== "Tab") return;
      const dialog = dialogRef.current;
      if (!dialog) return;
      const focusable = Array.from(
        dialog.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR),
      ).filter(
        (el) =>
          el.getClientRects().length > 0 &&
          el.getAttribute("aria-hidden") !== "true" &&
          !el.closest("[inert]"),
      );
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (!first || !last) {
        e.preventDefault();
        if (closeRef.current && !closeRef.current.disabled) {
          closeRef.current.focus();
        } else {
          dialog.focus();
        }
        return;
      }
      const active = document.activeElement;
      if (focusable.length === 1) {
        e.preventDefault();
        first.focus();
        return;
      }
      if (e.shiftKey) {
        if (active === first || active === dialog || !dialog.contains(active)) {
          e.preventDefault();
          last.focus();
        }
      } else if (
        active === last ||
        active === dialog ||
        !dialog.contains(active)
      ) {
        e.preventDefault();
        first.focus();
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  useEffect(() => {
    return () => {
      const prev = returnFocusRef.current;
      returnFocusRef.current = null;
      if (prev && prev.isConnected) {
        prev.focus();
      }
    };
  }, []);

  const mod = isMac ? "⌘" : "Ctrl";

  const groups: readonly ShortcutGroup[] = [
    {
      heading: "Tree & Lines",
      items: [
        { keys: ["←", "→"], label: "Step backward / forward a ply" },
        { keys: ["Home", "End"], label: "Jump to start / end of line" },
        { keys: ["[", "]"], label: "Cycle candidate branches" },
        { keys: ["1", "9"], label: "Jump to candidate A – I" },
        { keys: ["⌫"], label: "Prune current leaf move" },
        { keys: [mod, "Z"], label: "Undo last prune (5s)" },
      ],
    },
    {
      heading: "Board & Focus",
      items: [
        { keys: ["Z"], label: "Toggle calm Zen mode" },
        { keys: ["F"], label: "Flip board orientation" },
        { keys: [mod, "↵"], label: "Commit calculation" },
        { keys: ["H"], label: "Hold 450ms for hint (post-commit)" },
        { keys: ["?"], label: "Toggle this shortcuts sheet" },
        { keys: ["Esc"], label: "Close modal / exit Zen / return to start" },
      ],
    },
  ];

  return (
    <Veil
      open={open}
      ref={dialogRef}
      tabIndex={-1}
      className="wb-modal-bg sb-shortcut-bg"
      role="dialog"
      aria-modal="true"
      aria-label="Keyboard shortcuts"
      data-testid="shortcut-sheet"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="wb-modal sb-shortcut-modal">
        <div className="sb-shortcut-head">
          <div>
            <h2>Keyboard shortcuts</h2>
            <p className="sb-small muted m-0">
              Active whenever you are not typing in a note or menu.
            </p>
          </div>
          <button
            ref={closeRef}
            type="button"
            className="b quiet sm"
            aria-label="Close shortcuts"
            onClick={onClose}
          >
            Done
          </button>
        </div>

        <div className="sb-shortcut-grid">
          {groups.map((group) => (
            <section key={group.heading} className="sb-shortcut-col">
              <h3 className="sb-shortcut-group">{group.heading}</h3>
              <dl className="sb-shortcut-list">
                {group.items.map((item) => (
                  <div key={item.label} className="sb-shortcut-row">
                    <dt>{item.label}</dt>
                    <dd>
                      {item.keys.map((k, idx) => (
                        <span
                          key={`${k}-${idx}`}
                          className="sb-shortcut-keywrap"
                        >
                          {idx > 0 && item.keys[0] === "1" ? (
                            <span
                              className="sb-shortcut-sep"
                              aria-hidden="true"
                            >
                              –
                            </span>
                          ) : null}
                          <kbd className="ui-kbd">{k}</kbd>
                        </span>
                      ))}
                    </dd>
                  </div>
                ))}
              </dl>
            </section>
          ))}
        </div>
      </div>
    </Veil>
  );
}
