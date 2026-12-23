import {
  useContext,
  useEffect,
  useRef,
  useState,
  type MouseEvent,
} from "react";
import { type ConsistencySummary, type SessionState } from "../api/schemas";
import { useWorkbenchPrefs } from "../features/capture/localStore";
import { ConsistencyContext } from "../lib/ConsistencyContext";
import { enterDemo, isDemoOn, leaveDemo } from "../lib/demoMode";
import { buildAppHref, navigate, useLocation } from "../lib/router";
import { Button, LinkButton } from "./Button";
import { ThemeChoice } from "./Controls";
import { DemoBadge } from "./DemoBadge";
import {
  DrillsNavIcon,
  GamesNavIcon,
  MenuIcon,
  PersonIcon,
  ProgressNavIcon,
  SettingsNavIcon,
  TodayNavIcon,
} from "./Icons";
import { Pop } from "./Presence";
import { Wordmark } from "./Wordmark";

export interface NavItem {
  id: string;
  label: string;
  href: string;
}

const APP_NAV_ITEMS: readonly NavItem[] = [
  { id: "today", label: "Today", href: "/today" },
  { id: "drills", label: "Drills", href: "/drills" },
  { id: "games", label: "Games", href: "/games" },
  { id: "progress", label: "Progress", href: "/progress" },
  { id: "archive", label: "Archive", href: "/archive" },
];

function ThisWeekTracker({ consistency }: { consistency: ConsistencySummary }) {
  if (!consistency.enabled || consistency.currentTargetDays === null) {
    return null;
  }
  const target = Math.max(1, consistency.currentTargetDays);
  const active = Math.min(target, consistency.currentWeekActiveDays);
  return (
    <span className="week" title={`Training days this week, target ${target}`}>
      <span className="sr-only">
        This week: {consistency.currentWeekActiveDays} of {target} training days
      </span>
      <span className="lbl" aria-hidden="true">
        This week
      </span>
      <span className="slots" aria-hidden="true">
        {Array.from({ length: target }, (_, i) => (
          <i key={i} className={i < active ? "on" : undefined} />
        ))}
      </span>
      <b aria-hidden="true">
        {consistency.currentWeekActiveDays} of {target}
      </b>
    </span>
  );
}

export interface AppBarProps {
  variant: "landing" | "app";
  current?:
    | "today"
    | "drills"
    | "games"
    | "progress"
    | "archive"
    | "settings"
    | "plan"
    | "session"
    | undefined;
  session: SessionState;
  search: string;
  showPricingNav?: boolean | undefined;
  consistency?: ConsistencySummary | null | undefined;
  onTryPosition?: (() => void) | undefined;
  onSignIn?: (() => void) | undefined;
  onSignOut?: (() => void) | undefined;
  busyAction?: string | null | undefined;
}

export function AppBar({
  variant,
  current,
  session,
  search,
  showPricingNav = false,
  consistency,
  onTryPosition,
  onSignIn,
  onSignOut,
  busyAction,
}: AppBarProps) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [accountOpen, setAccountOpen] = useState(false);
  const prefs = useWorkbenchPrefs();
  const barRef = useRef<HTMLElement>(null);
  const sharedConsistency = useContext(ConsistencyContext);
  const week = consistency ?? sharedConsistency;
  const loc = useLocation();

  useEffect(() => {
    if (!menuOpen && !accountOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setMenuOpen(false);
        setAccountOpen(false);
      }
    };
    const onPointerDown = (event: PointerEvent) => {
      if (
        event.target instanceof Node &&
        !barRef.current?.contains(event.target)
      ) {
        setMenuOpen(false);
        setAccountOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    document.addEventListener("pointerdown", onPointerDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("pointerdown", onPointerDown);
    };
  }, [menuOpen, accountOpen]);

  const navItems: NavItem[] =
    variant === "landing"
      ? [
          { id: "how-it-works", label: "How it works", href: "#how-it-works" },
          ...(showPricingNav
            ? [{ id: "pricing", label: "Pricing", href: "#pricing" }]
            : []),
        ]
      : APP_NAV_ITEMS.map((item) => ({
          ...item,
          href: buildAppHref(item.href, search),
        }));

  const handleNavClick = (
    event: MouseEvent<HTMLAnchorElement>,
    href: string,
  ) => {
    setMenuOpen(false);
    if (
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey ||
      event.button !== 0
    ) {
      return;
    }
    if (href.startsWith("/")) {
      event.preventDefault();
      navigate(href);
    }
  };

  const wordmarkHref =
    session.kind === "ACCOUNT"
      ? buildAppHref("/today", search)
      : buildAppHref("/", search);

  const isGuest = session.kind === "GUEST";
  const isAccount = session.kind === "ACCOUNT";

  const showMobileBottomNav =
    variant === "app" &&
    current !== "session" &&
    !loc.pathname.startsWith("/session") &&
    loc.pathname !== "/start" &&
    loc.pathname !== "/landing" &&
    !(loc.pathname === "/" && session.kind === "SIGNED_OUT");

  const mobileNavItems = [
    {
      id: "today",
      label: "Today",
      href: buildAppHref("/today", search),
      active: current === "today",
      icon: <TodayNavIcon />,
    },
    {
      id: "drills",
      label: "Drills",
      href: buildAppHref("/drills", search),
      active: current === "drills",
      icon: <DrillsNavIcon />,
    },
    {
      id: "games",
      label: "Games",
      href: buildAppHref("/games", search),
      active: current === "games",
      icon: <GamesNavIcon />,
    },
    {
      id: "progress",
      label: "Progress",
      href: buildAppHref("/progress", search),
      active: current === "progress",
      icon: <ProgressNavIcon />,
    },
    {
      id: "settings",
      label: "Settings",
      href: buildAppHref("/settings", search),
      active: current === "settings" || current === "plan",
      icon: <SettingsNavIcon />,
    },
  ] as const;

  return (
    <>
      <header className="abar" ref={barRef}>
        <Wordmark href={wordmarkHref} />
        <nav
          className="anav"
          aria-label={variant === "landing" ? "Site" : "Primary"}
        >
          {navItems.map((item) => (
            <a
              key={item.id}
              href={item.href}
              aria-current={current === item.id ? "page" : undefined}
              onClick={(e) => handleNavClick(e, item.href)}
            >
              {current === item.id ? (
                <i className="nav-here" aria-hidden="true" />
              ) : null}
              {item.label}
            </a>
          ))}
        </nav>
        <div className="end">
          <DemoBadge />
          {variant === "landing" ? (
            <>
              <Button
                variant="quiet"
                size="sm"
                className="hide-sm"
                disabled={busyAction === "signin"}
                onClick={onSignIn}
              >
                Sign in
              </Button>
              <Button
                size="sm"
                disabled={busyAction === "guest"}
                onClick={onTryPosition}
              >
                Try a position
              </Button>
            </>
          ) : isGuest ? (
            <>
              <span className="pill hide-sm">
                <span className="dot" />
                On this device
              </span>
              <Button
                size="sm"
                disabled={busyAction === "signin"}
                onClick={onSignIn}
              >
                Sign in
              </Button>
            </>
          ) : isAccount ? (
            <>
              {week && !prefs.hideStreaks ? (
                <ThisWeekTracker consistency={week} />
              ) : null}
              <button
                type="button"
                className="avatar"
                aria-label="Account"
                aria-expanded={accountOpen}
                onClick={() => {
                  setMenuOpen(false);
                  setAccountOpen((v) => !v);
                }}
              >
                <PersonIcon />
              </button>
            </>
          ) : (
            <>
              <Button
                variant="quiet"
                size="sm"
                className="hide-sm"
                disabled={busyAction === "signin"}
                onClick={onSignIn}
              >
                Sign in
              </Button>
              <LinkButton size="sm" href={buildAppHref("/", search)}>
                Home
              </LinkButton>
            </>
          )}
          <button
            type="button"
            className="menu-btn"
            aria-label="Menu"
            aria-expanded={menuOpen}
            onClick={() => {
              setAccountOpen(false);
              setMenuOpen((v) => !v);
            }}
          >
            <MenuIcon />
          </button>
        </div>

        <Pop
          open={menuOpen || accountOpen}
          className="menu-pop"
          role="dialog"
          aria-label="Menu"
        >
          {menuOpen ? (
            <div className="menu-pop-links">
              {navItems.map((item) => (
                <a
                  key={item.id}
                  href={item.href}
                  aria-current={current === item.id ? "page" : undefined}
                  onClick={(e) => handleNavClick(e, item.href)}
                >
                  {item.label}
                </a>
              ))}
              {isGuest ? (
                <>
                  <a
                    href={buildAppHref("/settings", search)}
                    aria-current={current === "settings" ? "page" : undefined}
                    onClick={(e) =>
                      handleNavClick(e, buildAppHref("/settings", search))
                    }
                  >
                    Settings
                  </a>
                  <a
                    href={buildAppHref("/plan", search)}
                    aria-current={current === "plan" ? "page" : undefined}
                    onClick={(e) =>
                      handleNavClick(e, buildAppHref("/plan", search))
                    }
                  >
                    Plan
                  </a>
                </>
              ) : null}
              {variant === "landing" || !isAccount ? (
                <button
                  type="button"
                  disabled={busyAction === "signin"}
                  onClick={() => {
                    setMenuOpen(false);
                    onSignIn?.();
                  }}
                >
                  {isGuest ? "Sign in / Create account" : "Sign in"}
                </button>
              ) : null}
            </div>
          ) : null}
          {isAccount ? (
            <div className="menu-pop-links">
              {session.tier ? (
                <span className="small muted">
                  Plan: {session.tier === "PRO" ? "Pro" : "Free"}
                </span>
              ) : null}
              <a
                href={buildAppHref("/settings", search)}
                aria-current={current === "settings" ? "page" : undefined}
                onClick={(e) => {
                  setAccountOpen(false);
                  handleNavClick(e, buildAppHref("/settings", search));
                }}
              >
                Settings
              </a>
              <a
                href={buildAppHref("/plan", search)}
                aria-current={current === "plan" ? "page" : undefined}
                onClick={(e) => {
                  setAccountOpen(false);
                  handleNavClick(e, buildAppHref("/plan", search));
                }}
              >
                Plan
              </a>
              {import.meta.env.DEV ? (
                <button
                  type="button"
                  onClick={isDemoOn() ? leaveDemo : enterDemo}
                >
                  {isDemoOn() ? "Leave demo data" : "Show demo data"}
                </button>
              ) : null}
              <button
                type="button"
                disabled={busyAction === "signout"}
                onClick={() => {
                  setAccountOpen(false);
                  setMenuOpen(false);
                  onSignOut?.();
                }}
              >
                Sign out
              </button>
            </div>
          ) : null}
          {isGuest ? (
            <span className="small muted">Saved on this device</span>
          ) : null}
          <div className="menu-pop-theme">
            <span className="small muted">Appearance</span>
            <ThemeChoice fill />
          </div>
        </Pop>
      </header>
      {showMobileBottomNav ? (
        <nav className="mnav" aria-label="Mobile navigation">
          {mobileNavItems.map((item) => (
            <a
              key={item.id}
              href={item.href}
              aria-current={item.active ? "page" : undefined}
              onClick={(e) => handleNavClick(e, item.href)}
            >
              {item.active ? (
                <i className="nav-here" aria-hidden="true" />
              ) : null}
              <span className="mnav-i" aria-hidden="true">
                {item.icon}
              </span>
              <span className="mnav-l">{item.label}</span>
            </a>
          ))}
        </nav>
      ) : null}
    </>
  );
}
