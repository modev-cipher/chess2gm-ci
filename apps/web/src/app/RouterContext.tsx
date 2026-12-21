import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type AnchorHTMLAttributes,
  type MouseEvent,
  type ReactNode,
} from "react";
import { matchRoute, type RouteMatch } from "./router";

export interface NavigateOptions {
  replace?: boolean;
}

export interface RouterContextValue {
  pathname: string;
  route: RouteMatch;
  navigate: (to: string, options?: NavigateOptions) => void;
}

const RouterContext = createContext<RouterContextValue | null>(null);

export function RouterProvider({ children }: { children: ReactNode }) {
  const [pathname, setPathname] = useState<string>(
    () => window.location.pathname,
  );

  useEffect(() => {
    const onPopState = () => {
      setPathname(window.location.pathname);
    };
    window.addEventListener("popstate", onPopState);
    window.addEventListener("c2gm:navigate", onPopState);
    return () => {
      window.removeEventListener("popstate", onPopState);
      window.removeEventListener("c2gm:navigate", onPopState);
    };
  }, []);

  const navigate = useCallback((to: string, options?: NavigateOptions) => {
    const resolved = new URL(to, window.location.origin);
    if (resolved.origin !== window.location.origin) {
      window.location.assign(to);
      return;
    }
    const nextUrl = `${resolved.pathname}${resolved.search}${resolved.hash}`;
    const currentUrl = `${window.location.pathname}${window.location.search}${window.location.hash}`;
    if (nextUrl !== currentUrl) {
      if (options?.replace) {
        window.history.replaceState(null, "", nextUrl);
      } else {
        window.history.pushState(null, "", nextUrl);
      }
      window.dispatchEvent(new Event("c2gm:navigate"));
    }
    setPathname(resolved.pathname);
  }, []);

  const route = useMemo(() => matchRoute(pathname), [pathname]);

  const value = useMemo<RouterContextValue>(
    () => ({ pathname, route, navigate }),
    [pathname, route, navigate],
  );

  return (
    <RouterContext.Provider value={value}>{children}</RouterContext.Provider>
  );
}

export function useRouter(): RouterContextValue {
  const ctx = useContext(RouterContext);
  if (!ctx) {
    throw new Error("useRouter must be used inside RouterProvider");
  }
  return ctx;
}

export interface LinkProps extends Omit<
  AnchorHTMLAttributes<HTMLAnchorElement>,
  "href"
> {
  to: string;
  replace?: boolean;
}

export function Link({ to, replace, onClick, target, ...rest }: LinkProps) {
  const { navigate } = useRouter();

  const handleClick = (event: MouseEvent<HTMLAnchorElement>) => {
    onClick?.(event);
    if (
      event.defaultPrevented ||
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey ||
      (target !== undefined && target !== "_self")
    ) {
      return;
    }
    event.preventDefault();
    navigate(to, replace === undefined ? undefined : { replace });
  };

  return (
    <a
      href={to}
      {...(target !== undefined ? { target } : {})}
      onClick={handleClick}
      {...rest}
    />
  );
}
