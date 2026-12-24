import { useCallback, useEffect, useRef, useState } from "react";
import { ApiClientError, completeSignIn } from "../api/client";
import { Button, LinkButton } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { buildAppHref, navigate } from "../lib/router";

interface CapturedParams {
  state: string;
  code: string | undefined;
  token: string | undefined;
  redirect: string | null;
}

function sanitizeRelativeRedirect(raw: string | null | undefined): string {
  if (!raw || typeof raw !== "string") return "/today";
  const trimmed = raw.trim();
  if (/^\/(?!\/)/.test(trimmed)) return trimmed;
  return "/today";
}

function consumeStoredRedirect(state: string): string | null {
  if (!state) return null;
  try {
    const key = `c2gm:auth-redirect:${state}`;
    const value = window.sessionStorage.getItem(key);
    if (value !== null) {
      window.sessionStorage.removeItem(key);
      return value;
    }
  } catch {
    // Session storage unavailable.
  }
  return null;
}

export function AuthComplete({
  provider,
  search,
  onSessionRefresh,
}: {
  provider: string;
  search: string;
  onSessionRefresh: () => Promise<void>;
}) {
  const [captured] = useState<CapturedParams>(() => {
    const params = new URLSearchParams(search);
    const state = params.get("state") ?? "";
    return {
      state,
      code: params.get("code") ?? undefined,
      token: params.get("token") ?? undefined,
      redirect:
        params.get("redirect") ??
        params.get("redirectPath") ??
        consumeStoredRedirect(state),
    };
  });

  const isMagicLink = provider === "magic-link";
  const missingParams =
    !captured.state ||
    (!captured.code && !captured.token && provider !== "test");

  const [signInCompleted, setSignInCompleted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(
    missingParams
      ? "Sign-in return link is missing its verification parameters."
      : null,
  );
  const autoTriggeredRef = useRef(false);

  // Immediately scrub sensitive query parameters from browser history.
  useEffect(() => {
    if (typeof window !== "undefined" && window.location.search) {
      try {
        window.history.replaceState(null, "", window.location.pathname);
      } catch {
        // Ignore history restriction.
      }
    }
  }, []);

  const refreshAndRedirect = useCallback(
    async (serverRedirect?: string | null) => {
      setBusy(true);
      setError(null);
      try {
        await onSessionRefresh();
        const target = sanitizeRelativeRedirect(
          serverRedirect ?? captured.redirect,
        );
        navigate(target, { replace: true });
      } catch (err) {
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Signed in, but could not refresh your session. Retry below.",
        );
      } finally {
        setBusy(false);
      }
    },
    [captured.redirect, onSessionRefresh],
  );

  const runComplete = useCallback(async () => {
    if (missingParams || busy) return;
    if (signInCompleted) {
      await refreshAndRedirect();
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await completeSignIn(provider, {
        state: captured.state,
        code: captured.code,
        token: captured.token,
      });
      setSignInCompleted(true);
      const serverRedirect =
        res && typeof res === "object" && "redirectPath" in res
          ? (res as { redirectPath?: string | null }).redirectPath
          : null;
      await refreshAndRedirect(serverRedirect);
    } catch (err) {
      setError(
        err instanceof ApiClientError
          ? err.message
          : "Could not complete sign-in.",
      );
      setBusy(false);
    }
  }, [
    busy,
    captured.code,
    captured.state,
    captured.token,
    missingParams,
    provider,
    refreshAndRedirect,
    signInCompleted,
  ]);

  // OAuth / test callbacks complete once; email magic-link requires explicit user POST to defeat mail prefetchers.
  useEffect(() => {
    if (isMagicLink || missingParams || autoTriggeredRef.current) return;
    autoTriggeredRef.current = true;
    void runComplete();
  }, [isMagicLink, missingParams, runComplete]);

  return (
    <div className="scr">
      <main className="t">
        {error ? (
          <ErrorState
            title={
              signInCompleted
                ? "Session refresh did not finish"
                : "Sign-in did not finish"
            }
            message={error}
            onRetry={() => {
              void runComplete();
            }}
          />
        ) : isMagicLink && !busy && !signInCompleted ? (
          <div className="state-box" role="region" aria-label="Confirm sign-in">
            <h2>Confirm sign-in</h2>
            <p>
              Select the button below to complete your sign-in link in this
              browser.
            </p>
            <div className="row-actions mt-16">
              <Button
                variant="primary"
                onClick={() => void runComplete()}
                disabled={busy}
              >
                Complete Sign-In
              </Button>
            </div>
          </div>
        ) : (
          <div className="state-box" role="status">
            <h2>Signing you in…</h2>
            <p>Verifying your session with chess2gm.</p>
          </div>
        )}
        <div className="row-actions mt-16">
          <LinkButton variant="quiet" href={buildAppHref("/", "")}>
            Back to home
          </LinkButton>
        </div>
      </main>
    </div>
  );
}
