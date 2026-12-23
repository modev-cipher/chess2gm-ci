import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  claimGuestHistory,
  commitGuestSetAside,
  completeSignIn,
  eraseGuestData,
  prepareGuestSetAside,
  startGoogleSignIn,
  startMagicLinkSignIn,
  startTestSignIn,
} from "../api/client";
import type { ClaimOutcome, SessionState } from "../api/schemas";
import { clearPrincipalLocalState } from "../features/capture/localStore";
import { enterDemo } from "../lib/demoMode";
import { Button } from "./Button";
import { Veil } from "./Presence";

export const ERASURE_PHRASE = "ERASE MY DATA";

export function isSafeExternalRedirectUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw);
    if (parsed.protocol === "https:") return true;
    if (
      import.meta.env.DEV &&
      parsed.protocol === "http:" &&
      (parsed.hostname === "127.0.0.1" || parsed.hostname === "localhost")
    ) {
      return true;
    }
    return false;
  } catch {
    return false;
  }
}

function stashAuthRedirect(
  state: string | undefined,
  redirectPath: string,
): void {
  if (!state || !/^\/(?!\/)/.test(redirectPath)) return;
  try {
    window.sessionStorage.setItem(`c2gm:auth-redirect:${state}`, redirectPath);
  } catch {
    // Ignore storage unavailability.
  }
}

function useDialogFocusTrap(
  active: boolean,
  containerRef: React.RefObject<HTMLElement | null>,
  onEscape?: () => void,
) {
  useEffect(() => {
    if (!active) return;
    const previous =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    const container = containerRef.current;
    const focusables = () =>
      container
        ? Array.from(
            container.querySelectorAll<HTMLElement>(
              'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
            ),
          )
        : [];
    const firstEl = focusables()[0];
    firstEl?.focus();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && onEscape) {
        e.preventDefault();
        onEscape();
        return;
      }
      if (e.key !== "Tab") return;
      const items = focusables();
      if (items.length === 0) return;
      const first = items[0]!;
      const last = items[items.length - 1]!;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      previous?.focus();
    };
  }, [active, containerRef, onEscape]);
}

export function SignInSheet({
  open,
  redirectPath,
  onClose,
  onSessionRefresh,
}: {
  open: boolean;
  redirectPath: string;
  onClose: () => void;
  onSessionRefresh: () => Promise<void>;
}) {
  const [email, setEmail] = useState("");
  const [magicState, setMagicState] = useState<string | null>(null);
  const [manualToken, setManualToken] = useState("");
  const [testSubject, setTestSubject] = useState("local-player");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const dialogRef = useRef<HTMLElement | null>(null);

  useDialogFocusTrap(open, dialogRef, onClose);

  useEffect(() => {
    if (!open) {
      setEmail("");
      setMagicState(null);
      setManualToken("");
      setBusy(null);
      setError(null);
      setMessage(null);
    }
  }, [open]);

  const handleGoogle = async () => {
    setBusy("google");
    setError(null);
    setMessage(null);
    try {
      const res = await startGoogleSignIn(redirectPath);
      if (res.authorizationUrl) {
        if (!isSafeExternalRedirectUrl(res.authorizationUrl)) {
          setError("Sign-in redirect URL was rejected by security policy.");
          return;
        }
        stashAuthRedirect(res.state, redirectPath);
        window.location.assign(res.authorizationUrl);
        return;
      }
      setMessage(
        "Google sign-in is not configured with a redirect URL in this environment.",
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : "Google sign-in failed.");
    } finally {
      setBusy(null);
    }
  };

  const handleMagicStart = async (event: FormEvent) => {
    event.preventDefault();
    const trimmed = email.trim();
    if (!trimmed) {
      setError("Enter your email address first.");
      return;
    }
    setBusy("magic");
    setError(null);
    setMessage(null);
    try {
      const res = await startMagicLinkSignIn(trimmed, redirectPath);
      stashAuthRedirect(res.state, redirectPath);
      setMagicState(res.state);
      setMessage(
        "If this address can receive mail here, a sign-in link has been sent. Open it in this browser.",
      );
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Could not send a sign-in link.",
      );
    } finally {
      setBusy(null);
    }
  };

  const handleMagicComplete = async (event: FormEvent) => {
    event.preventDefault();
    if (!magicState || !manualToken.trim()) {
      setError("Enter the sign-in token from your email.");
      return;
    }
    setBusy("magic-complete");
    setError(null);
    try {
      await completeSignIn("magic-link", {
        state: magicState,
        token: manualToken.trim(),
      });
      await onSessionRefresh();
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Invalid or expired code.");
    } finally {
      setBusy(null);
    }
  };

  const handleTestProvider = async () => {
    setBusy("test");
    setError(null);
    setMessage(null);
    try {
      const subject = testSubject || "local-player";
      const start = await startTestSignIn(subject);
      await completeSignIn("test", { state: start.state, token: subject });
      await onSessionRefresh();
      onClose();
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Test provider is unavailable on this server.",
      );
    } finally {
      setBusy(null);
    }
  };

  return (
    <Veil
      open={open}
      className="sheet-backdrop"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <section
        ref={dialogRef}
        className="sheet-card"
        role="dialog"
        aria-modal="true"
        aria-labelledby="signin-sheet-title"
      >
        <div className="sheet-head">
          <div>
            <h2 id="signin-sheet-title">Sign in to chess2gm</h2>
            <p className="small muted">
              Keep your progress and imported games across devices.
            </p>
          </div>
          <Button variant="quiet" size="sm" onClick={onClose}>
            Close
          </Button>
        </div>

        {error ? (
          <p className="sheet-alert err" role="alert">
            {error}
          </p>
        ) : null}
        {message ? (
          <p className="sheet-alert" role="status">
            {message}
          </p>
        ) : null}

        <div className="sheet-stack">
          <Button
            variant="primary"
            disabled={busy !== null}
            onClick={() => void handleGoogle()}
          >
            {busy === "google"
              ? "Connecting to Google…"
              : "Continue with Google"}
          </Button>

          <form
            className="sheet-form"
            onSubmit={(e) => void handleMagicStart(e)}
          >
            <label htmlFor="signin-email" className="small">
              Email sign-in link
            </label>
            <div className="sheet-row">
              <input
                id="signin-email"
                type="email"
                autoComplete="email"
                placeholder="you@example.com"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                disabled={busy !== null}
              />
              <Button type="submit" disabled={busy !== null || !email.trim()}>
                {busy === "magic" ? "Sending…" : "Send link"}
              </Button>
            </div>
          </form>

          {magicState ? (
            <form
              className="sheet-form"
              onSubmit={(e) => void handleMagicComplete(e)}
            >
              <label htmlFor="signin-token" className="small">
                Or paste the one-time token
              </label>
              <div className="sheet-row">
                <input
                  id="signin-token"
                  type="text"
                  autoComplete="one-time-code"
                  placeholder="Paste sign-in token"
                  value={manualToken}
                  onChange={(e) => setManualToken(e.target.value)}
                  disabled={busy !== null}
                />
                <Button
                  type="submit"
                  disabled={busy !== null || !manualToken.trim()}
                >
                  {busy === "magic-complete" ? "Signing in…" : "Complete"}
                </Button>
              </div>
            </form>
          ) : null}

          {import.meta.env.DEV ? (
            <details className="sheet-dev">
              <summary className="small muted">
                Local test sign-in (dev)
              </summary>
              <Button disabled={busy !== null} onClick={enterDemo}>
                Look around with demo data
              </Button>
              <div className="sheet-row">
                <input
                  type="text"
                  aria-label="Test account subject"
                  value={testSubject}
                  onChange={(e) => setTestSubject(e.target.value)}
                  disabled={busy !== null}
                />
                <Button
                  size="sm"
                  disabled={busy !== null}
                  onClick={() => void handleTestProvider()}
                >
                  Sign in as test user
                </Button>
              </div>
            </details>
          ) : null}
        </div>
      </section>
    </Veil>
  );
}

export function GuestDecisionModal({
  session,
  fixturePreset,
  onSessionRefresh,
  onSignOut,
  onClaimOutcome,
}: {
  session: SessionState;
  fixturePreset: string | null;
  onSessionRefresh: () => Promise<void>;
  onSignOut: () => Promise<void>;
  onClaimOutcome?: ((outcome: ClaimOutcome) => void) | undefined;
}) {
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmErase, setConfirmErase] = useState(false);
  const [erasePhrase, setErasePhrase] = useState("");
  const [claimNote, setClaimNote] = useState<ClaimOutcome | null>(null);
  const modalRef = useRef<HTMLElement | null>(null);
  const visible =
    session.kind === "ACCOUNT" && Boolean(session.guestDecisionPending);

  useDialogFocusTrap(visible, modalRef);

  const handleAttach = async () => {
    setBusy("attach");
    setError(null);
    if (import.meta.env.DEV && fixturePreset) {
      const outcome: ClaimOutcome = {
        action: "CLAIMED",
        principalId:
          ("principalId" in session ? session.principalId : null) ??
          "prin-account",
        readOnlyUnresolvedRuns: 0,
        replayed: false,
      };
      setClaimNote(outcome);
      onClaimOutcome?.(outcome);
      setBusy(null);
      return;
    }
    try {
      const outcome = await claimGuestHistory();
      setClaimNote(outcome);
      onClaimOutcome?.(outcome);
      await onSessionRefresh();
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Could not attach guest practice right now.",
      );
    } finally {
      setBusy(null);
    }
  };

  const handleSetAside = async () => {
    setBusy("aside");
    setError(null);
    if (import.meta.env.DEV && fixturePreset) {
      setBusy(null);
      return;
    }
    try {
      await prepareGuestSetAside();
      await commitGuestSetAside();
      clearPrincipalLocalState(null, { broadcast: true });
      await onSessionRefresh();
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Could not keep the guest session separate right now.",
      );
    } finally {
      setBusy(null);
    }
  };

  const handleEraseGuest = async () => {
    if (erasePhrase.trim() !== ERASURE_PHRASE) {
      setError(`Type "${ERASURE_PHRASE}" to confirm.`);
      return;
    }
    setBusy("erase");
    setError(null);
    try {
      await eraseGuestData(erasePhrase.trim());
      clearPrincipalLocalState(null, {
        eraseLinkedHandles: true,
        broadcast: true,
      });
      await onSessionRefresh();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Could not erase guest data.",
      );
    } finally {
      setBusy(null);
    }
  };

  const handleSignOutPending = async () => {
    setBusy("signout");
    setError(null);
    try {
      await onSignOut();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not sign out.");
    } finally {
      setBusy(null);
    }
  };

  return (
    <Veil open={visible} className="sheet-backdrop" role="presentation">
      <section
        ref={modalRef}
        className="sheet-card"
        role="dialog"
        aria-modal="true"
        aria-labelledby="guest-decision-title"
      >
        <div className="sheet-head">
          <div>
            <h2 id="guest-decision-title">Guest practice on this device</h2>
            <p className="small muted">
              Choose whether to attach this browser&apos;s guest work to your
              account or keep it separate without mixing it.
            </p>
          </div>
        </div>

        {error ? (
          <p className="sheet-alert err" role="alert">
            {error}
          </p>
        ) : null}

        {claimNote && claimNote.readOnlyUnresolvedRuns > 0 ? (
          <p className="sheet-alert" role="status">
            Attached. {claimNote.readOnlyUnresolvedRuns} unresolved guest runs
            are kept as read-only history while your account runs stay primary.
          </p>
        ) : null}

        <div className="sheet-stack">
          <div className="sheet-choice">
            <div>
              <strong>Attach guest history to my account</strong>
              <p className="small muted">
                Brings guest positions, imports, and history into this account.
              </p>
            </div>
            <Button
              variant="primary"
              disabled={busy !== null}
              onClick={() => void handleAttach()}
            >
              {busy === "attach" ? "Attaching…" : "Attach guest history"}
            </Button>
          </div>

          <div className="sheet-choice">
            <div>
              <strong>Keep apart</strong>
              <p className="small muted">
                Stays on this browser, never mixed with your account. Comes back
                when you sign out.
              </p>
            </div>
            <Button
              disabled={busy !== null}
              onClick={() => void handleSetAside()}
            >
              {busy === "aside" ? "Setting aside…" : "Keep apart"}
            </Button>
          </div>

          <div className="sheet-choice">
            <div>
              <strong>Delete guest history instead</strong>
              <p className="small muted">
                Permanently deletes the guest runs, audits, and imports on this
                device.
              </p>
            </div>
            {!confirmErase ? (
              <Button
                variant="quiet"
                disabled={busy !== null}
                onClick={() => setConfirmErase(true)}
              >
                Delete guest history
              </Button>
            ) : (
              <div className="sheet-erase-confirm">
                <p className="small muted">
                  This permanently deletes the guest runs, drafts, imported
                  games and kept positions on this device. It cannot be undone.
                </p>
                <div className="sheet-row">
                  <input
                    type="text"
                    placeholder={ERASURE_PHRASE}
                    aria-label="Type ERASE MY DATA to confirm guest erasure"
                    value={erasePhrase}
                    onChange={(e) => setErasePhrase(e.target.value)}
                    disabled={busy !== null}
                  />
                  <Button
                    disabled={
                      busy !== null || erasePhrase.trim() !== ERASURE_PHRASE
                    }
                    onClick={() => void handleEraseGuest()}
                  >
                    Confirm delete
                  </Button>
                </div>
              </div>
            )}
          </div>

          <div className="sheet-foot">
            <Button
              variant="quiet"
              size="sm"
              disabled={busy !== null}
              onClick={() => void handleSignOutPending()}
            >
              Sign out without deciding
            </Button>
          </div>
        </div>
      </section>
    </Veil>
  );
}
