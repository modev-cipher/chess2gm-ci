import { useCallback, useEffect, useRef, useState } from "react";
import { commitGuestSetAside, fetchSession, signOut } from "./api/client";
import type { ClaimOutcome, SessionState } from "./api/schemas";
import { RouterProvider } from "./app/RouterContext";
import { AppBar } from "./components/AppBar";
import { Button } from "./components/Button";
import { LightField } from "./components/LightField";
import { GuestDecisionModal, SignInSheet } from "./components/SignInSheet";
import { AboutScreen } from "./features/about/AboutScreen";
import { ArchiveScreen } from "./features/archive/ArchiveScreen";
import {
  clearPrincipalLocalState,
  setActivePrincipalScope,
  subscribeCrossTabAuthWipe,
} from "./features/capture/localStore";
import { SessionScreen as StillBoardSessionScreen } from "./features/session/StillBoardSessionScreen";
import { AppShell } from "./features/shell/AppShell";
import { withDrillsTab } from "./features/study/studyPrefs";
import { SessionSummaryScreen } from "./features/summary/SessionSummaryScreen";
import {
  navigate,
  parseFixturePreset,
  openingPlace,
  parseRoute,
  useLocation,
} from "./lib/router";
import { applyTheme, getTheme } from "./lib/theme";
import { ConsistencyContext } from "./lib/ConsistencyContext";
import { useConsistency } from "./lib/useConsistency";
import { swapScreen } from "./lib/transition";
import { AuthComplete } from "./screens/AuthComplete";
import { Drills } from "./screens/Drills";
import { Games } from "./screens/Games";
import { Landing } from "./screens/Landing";
import { Plan } from "./screens/Plan";
import { Progress } from "./screens/Progress";
import { Settings } from "./screens/Settings";
import { Start } from "./screens/Start";
import { Today } from "./screens/Today";

const SIGNED_OUT_SESSION: SessionState = {
  kind: "SIGNED_OUT",
};

/** Long enough for a slow answer, short enough not to look broken when none comes. */
const SESSION_WAIT_MS = 2500;

const FIRST_FONTS = [
  '400 1em "Geist Sans"',
  '500 1em "Geist Sans"',
  '600 1em "Geist Sans"',
  '400 1em "Literata"',
  '600 1em "Literata"',
] as const;

/** The first screen waits for its letters, so nothing moves when they arrive. */
async function fontsReady(): Promise<void> {
  if (typeof document.fonts?.load !== "function") return;
  await Promise.allSettled(
    FIRST_FONTS.map((font) => document.fonts.load(font)),
  );
}

function sessionPrincipalId(s: SessionState): string | null {
  return "principalId" in s ? (s.principalId ?? null) : null;
}

function sessionPendingHandoff(s: SessionState) {
  return "guestHandoffPending" in s ? (s.guestHandoffPending ?? null) : null;
}

export function App() {
  const loc = useLocation();
  const parsed = parseRoute(loc.pathname);
  const fixturePreset = parseFixturePreset(loc.search);
  const searchParams = new URLSearchParams(loc.search);
  const legacyShellLatchedRef = useRef(false);
  if (
    searchParams.get("fixture") === "1" ||
    searchParams.get("shell") === "legacy" ||
    loc.pathname.startsWith("/dev/")
  ) {
    legacyShellLatchedRef.current = true;
  }
  const isLegacyShell = legacyShellLatchedRef.current;
  const isFixtureMode =
    searchParams.get("fixture") === "1" ||
    loc.pathname.startsWith("/dev/") ||
    fixturePreset !== null;

  const [session, setSession] = useState<SessionState>(SIGNED_OUT_SESSION);
  const [known, setKnown] = useState(false);
  const revealedRef = useRef(false);
  const [signInOpen, setSignInOpen] = useState(false);
  const [claimBanner, setClaimBanner] = useState<ClaimOutcome | null>(null);
  const [sessionError, setSessionError] = useState<string | null>(null);
  const attemptedHandoffsRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    applyTheme(getTheme());
  }, []);

  useEffect(() => {
    if (isLegacyShell) {
      void import("./style.css");
    }
  }, [isLegacyShell]);

  const loadSession = useCallback(async () => {
    if (isFixtureMode) {
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("./dev/fixtures");
        const next = fx.getFixtureSession(fixturePreset);
        setSession(next);
        setActivePrincipalScope(sessionPrincipalId(next));
      }
      return;
    }
    try {
      const next = await fetchSession();
      setSession(next);
      setActivePrincipalScope(sessionPrincipalId(next));
      setSessionError(null);
    } catch {
      // Keep current session state on transient network failure.
    }
  }, [fixturePreset, isFixtureMode]);

  useEffect(() => {
    const reveal = () => {
      if (revealedRef.current) return;
      revealedRef.current = true;
      if (isLegacyShell) setKnown(true);
      else swapScreen("page", () => setKnown(true), openingPlace());
    };
    const timer = window.setTimeout(reveal, SESSION_WAIT_MS);
    void Promise.all([loadSession(), fontsReady()]).then(reveal);
    return () => window.clearTimeout(timer);
  }, [isLegacyShell, loadSession]);

  useEffect(() => {
    return subscribeCrossTabAuthWipe(() => {
      setSession(SIGNED_OUT_SESSION);
      setActivePrincipalScope(null);
      setClaimBanner(null);
      void loadSession();
    });
  }, [loadSession]);

  const pendingHandoff = sessionPendingHandoff(session);

  useEffect(() => {
    if (isFixtureMode) return;
    const pending = pendingHandoff;
    if (!pending) return;
    const key = `${pending.handoffId}:${pending.kind}`;
    if (attemptedHandoffsRef.current.has(key)) return;
    attemptedHandoffsRef.current.add(key);

    let active = true;
    async function recover() {
      try {
        if (pending?.kind === "SET_ASIDE") {
          await commitGuestSetAside();
        } else if (pending?.kind === "SIGN_OUT_RESTORE") {
          await signOut();
        }
        if (active) await loadSession();
      } catch {
        // Attempted once per handoffId; avoid infinite recovery loops.
      }
    }
    void recover();
    return () => {
      active = false;
    };
  }, [isFixtureMode, loadSession, pendingHandoff]);

  const activePrincipal = sessionPrincipalId(session);
  const consistency = useConsistency(session, fixturePreset);

  const handleSignOut = useCallback(async () => {
    setSessionError(null);
    try {
      await signOut();
      clearPrincipalLocalState(activePrincipal, { broadcast: true });
      setSession(SIGNED_OUT_SESSION);
      setActivePrincipalScope(null);
      await loadSession();
    } catch (err) {
      setSessionError(
        err instanceof Error ? err.message : "Could not sign out right now.",
      );
    }
  }, [activePrincipal, loadSession]);

  const handleNavigate = useCallback((href: string, replace?: boolean) => {
    navigate(href, replace === undefined ? undefined : { replace });
  }, []);

  const handleCloseSignIn = useCallback(() => {
    setSignInOpen(false);
  }, []);

  const handleOpenSignIn = useCallback(() => {
    setSignInOpen(true);
  }, []);

  if (parsed.route === "/auth/complete" && parsed.authProvider) {
    return (
      <>
        <LightField />
        <AuthComplete
          provider={parsed.authProvider}
          search={loc.search}
          onSessionRefresh={loadSession}
        />
      </>
    );
  }

  if (isLegacyShell) {
    return (
      <RouterProvider>
        <AppShell />
      </RouterProvider>
    );
  }

  // Nobody is shown the signed-out page while we are still finding out who they are.
  if (!known) {
    return (
      <>
        <LightField />
        <div className="scr" aria-busy="true" />
      </>
    );
  }

  let screen: React.ReactNode;
  switch (parsed.route) {
    case "/":
      screen =
        session.kind === "SIGNED_OUT" && !fixturePreset ? (
          <Landing
            session={session}
            search={loc.search}
            onSessionRefresh={loadSession}
            onSignIn={handleOpenSignIn}
          />
        ) : (
          <Today
            session={session}
            search={loc.search}
            fixturePreset={fixturePreset}
            onSignIn={handleOpenSignIn}
            onSignOut={handleSignOut}
            onSessionRefresh={loadSession}
          />
        );
      break;
    case "/today":
      screen = (
        <Today
          session={session}
          search={loc.search}
          fixturePreset={fixturePreset}
          onSignIn={handleOpenSignIn}
          onSignOut={handleSignOut}
          onSessionRefresh={loadSession}
        />
      );
      break;
    case "/drills":
    case "/drills/repertoire":
    case "/train":
      screen = (
        <Drills
          session={session}
          search={
            parsed.route === "/drills/repertoire"
              ? withDrillsTab("openings", loc.search)
              : loc.search
          }
          fixturePreset={fixturePreset}
          onSignIn={handleOpenSignIn}
          onSignOut={handleSignOut}
        />
      );
      break;
    case "/games":
      screen = (
        <Games
          session={session}
          search={loc.search}
          fixturePreset={fixturePreset}
          onSignIn={handleOpenSignIn}
          onSignOut={handleSignOut}
          onSessionRefresh={loadSession}
        />
      );
      break;
    case "/progress":
      screen = (
        <Progress
          session={session}
          search={loc.search}
          fixturePreset={fixturePreset}
          onSessionRefresh={loadSession}
          onSignIn={handleOpenSignIn}
          onSignOut={handleSignOut}
        />
      );
      break;
    case "/about":
      screen = (
        <div className="scr sb-page co-page">
          <AppBar
            variant="app"
            session={session}
            search={loc.search}
            onSignIn={handleOpenSignIn}
            onSignOut={() => void handleSignOut()}
          />
          <main className="sb-main">
            <AboutScreen search={loc.search} />
          </main>
        </div>
      );
      break;
    case "/archive":
      screen = (
        <RouterProvider>
          <div className="scr sb-page co-page">
            <AppBar
              variant="app"
              current="archive"
              session={session}
              search={loc.search}
              onSignIn={handleOpenSignIn}
              onSignOut={() => void handleSignOut()}
            />
            <main className="sb-main">
              <ArchiveScreen />
            </main>
          </div>
        </RouterProvider>
      );
      break;
    case "/sessions/summary":
      screen = (
        <RouterProvider>
          <div className="scr sb-page co-page">
            <AppBar
              variant="app"
              current="today"
              session={session}
              search={loc.search}
              onSignIn={handleOpenSignIn}
              onSignOut={() => void handleSignOut()}
            />
            <main className="sb-main">
              <SessionSummaryScreen sessionId={parsed.sessionId ?? ""} />
            </main>
          </div>
        </RouterProvider>
      );
      break;
    case "/settings":
      screen = (
        <Settings
          session={session}
          search={loc.search}
          fixturePreset={fixturePreset}
          onSignIn={handleOpenSignIn}
          onSignOut={handleSignOut}
          onSessionRefresh={loadSession}
        />
      );
      break;
    case "/plan":
      screen = (
        <Plan
          session={session}
          search={loc.search}
          fixturePreset={fixturePreset}
          onSignIn={handleOpenSignIn}
          onSignOut={handleSignOut}
        />
      );
      break;
    case "/start":
      screen = (
        <Start
          session={session}
          search={loc.search}
          fixturePreset={fixturePreset}
          onSignIn={handleOpenSignIn}
          onSignOut={handleSignOut}
          onSessionRefresh={loadSession}
        />
      );
      break;
    case "/session":
      screen = (
        <StillBoardSessionScreen
          key={parsed.runId ?? (parsed.isSummary ? "summary" : "queue")}
          runIdFromPath={parsed.runId}
          isSummaryRoute={parsed.isSummary}
          session={session}
          search={loc.search}
          fixturePreset={fixturePreset}
          onNavigate={handleNavigate}
          onSignOut={handleSignOut}
        />
      );
      break;
    default:
      screen = (
        <div className="scr">
          <AppBar
            variant="app"
            session={session}
            search={loc.search}
            onSignIn={handleOpenSignIn}
            onSignOut={() => void handleSignOut()}
          />
          <main className="t">
            <div className="state-box" role="alert">
              <h1>Page not found</h1>
              <p>The page {loc.pathname} does not exist.</p>
              <div className="row-actions mt-16">
                <Button
                  variant="primary"
                  onClick={() => handleNavigate("/today")}
                >
                  Go to Today
                </Button>
              </div>
            </div>
          </main>
        </div>
      );
      break;
  }

  return (
    <>
      <LightField />
      {claimBanner && claimBanner.readOnlyUnresolvedRuns > 0 ? (
        <div className="notice-bar m-0" role="status">
          <span>
            Guest history attached. {claimBanner.readOnlyUnresolvedRuns}{" "}
            unresolved guest runs are kept as read-only history while your
            account runs stay primary.
          </span>
          <Button
            variant="quiet"
            size="sm"
            onClick={() => setClaimBanner(null)}
          >
            Dismiss
          </Button>
        </div>
      ) : null}
      {sessionError ? (
        <div className="notice-bar err m-0" role="alert">
          <span>{sessionError}</span>
          <Button
            variant="quiet"
            size="sm"
            onClick={() => setSessionError(null)}
          >
            Dismiss
          </Button>
        </div>
      ) : null}
      <ConsistencyContext value={consistency}>{screen}</ConsistencyContext>
      <SignInSheet
        open={signInOpen}
        redirectPath={`${loc.pathname}${loc.search}`}
        onClose={handleCloseSignIn}
        onSessionRefresh={loadSession}
      />
      <GuestDecisionModal
        session={session}
        fixturePreset={fixturePreset}
        onSessionRefresh={loadSession}
        onSignOut={handleSignOut}
        onClaimOutcome={setClaimBanner}
      />
    </>
  );
}
