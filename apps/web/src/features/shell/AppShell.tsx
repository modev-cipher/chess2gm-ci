import { PRIMARY_NAV_ITEMS, type RouteMatch } from "../../app/router";
import { Link, useRouter } from "../../app/RouterContext";
import { ArchiveScreen } from "../archive/ArchiveScreen";
import { BoardPreviewPage } from "../board/BoardPreviewPage";
import { CapturePreviewPage } from "../capture/CapturePreviewPage";
import { FoundationPage } from "../foundation/FoundationPage";
import { GamesScreen } from "../games/GamesScreen";
import { HomeScreen } from "../home/HomeScreen";
import { ProgressScreen } from "../progress/ProgressScreen";
import { SessionScreen } from "../session/SessionScreen";
import { SettingsPage } from "../settings/SettingsPage";
import { SessionSummaryScreen } from "../summary/SessionSummaryScreen";

function NotFoundScreen({ pathname }: { readonly pathname: string }) {
  return (
    <section className="page-section">
      <div className="page-header">
        <h1>Page not found</h1>
        <p className="page-lead">
          No screen is registered for <code>{pathname}</code>.
        </p>
      </div>
      <div className="placeholder-card">
        <Link to="/" className="shell-action-link">
          Return to Today
        </Link>
      </div>
    </section>
  );
}

function renderRoute(route: RouteMatch) {
  switch (route.kind) {
    case "home":
      return <HomeScreen />;
    case "session":
      return <SessionScreen runId={route.runId} />;
    case "sessionSummary":
      return <SessionSummaryScreen sessionId={route.sessionId} />;
    case "progress":
      return <ProgressScreen />;
    case "games":
      return <GamesScreen />;
    case "archive":
      return <ArchiveScreen />;
    case "settings":
      return <SettingsPage />;
    case "foundation":
      return <FoundationPage />;
    case "boardPreview":
      return <BoardPreviewPage />;
    case "capturePreview":
      return <CapturePreviewPage />;
    case "notFound":
      return <NotFoundScreen pathname={route.pathname} />;
  }
}

export function AppShell() {
  const { route } = useRouter();

  return (
    <div className="shell-root">
      <a href="#main-content" className="skip-link">
        Skip to content
      </a>

      <aside className="shell-rail" aria-label="Application">
        <div className="shell-rail-inner">
          <Link to="/" className="shell-brand">
            <span className="shell-brand-mark" aria-hidden="true">
              ♞
            </span>
            <span className="shell-brand-name">chess2gm</span>
          </Link>

          <nav className="shell-nav" aria-label="Primary">
            {PRIMARY_NAV_ITEMS.map((item) => {
              const active = route.kind === item.matchKind;
              return (
                <Link
                  key={item.to}
                  to={item.to}
                  className="shell-nav-link"
                  {...(active ? { "aria-current": "page" as const } : {})}
                >
                  {item.label}
                </Link>
              );
            })}
          </nav>
        </div>
      </aside>

      <main id="main-content" className="shell-main" tabIndex={-1}>
        <div className="shell-content">{renderRoute(route)}</div>
      </main>
    </div>
  );
}
