import type {
  AnchorHTMLAttributes,
  ButtonHTMLAttributes,
  MouseEvent,
  ReactNode,
} from "react";
import { navigate } from "../lib/router";

export type ButtonVariant = "default" | "primary" | "quiet" | "coach";
export type ButtonSize = "md" | "sm" | "lg";

function buttonClasses(
  variant: ButtonVariant = "default",
  size: ButtonSize = "md",
  extra?: string,
): string {
  const parts = ["b"];
  if (variant === "primary") parts.push("pri");
  else if (variant === "quiet") parts.push("quiet");
  else if (variant === "coach") parts.push("coach");
  if (size === "sm") parts.push("sm");
  else if (size === "lg") parts.push("lg");
  if (extra) parts.push(extra);
  return parts.join(" ");
}

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant | undefined;
  size?: ButtonSize | undefined;
  shortcut?: string | undefined;
  children: ReactNode;
}

export function Button({
  variant = "default",
  size = "md",
  shortcut,
  className,
  type = "button",
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      type={type}
      className={buttonClasses(variant, size, className)}
      data-lit={variant === "primary" || undefined}
      {...rest}
    >
      {children}
      {shortcut ? (
        <kbd className="ui-kbd" aria-hidden="true">
          {shortcut}
        </kbd>
      ) : null}
    </button>
  );
}

export interface LinkButtonProps extends AnchorHTMLAttributes<HTMLAnchorElement> {
  href: string;
  variant?: ButtonVariant | undefined;
  size?: ButtonSize | undefined;
  shortcut?: string | undefined;
  children: ReactNode;
}

export function LinkButton({
  href,
  variant = "default",
  size = "md",
  shortcut,
  className,
  onClick,
  children,
  ...rest
}: LinkButtonProps) {
  const handleClick = (event: MouseEvent<HTMLAnchorElement>) => {
    onClick?.(event);
    if (
      event.defaultPrevented ||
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

  return (
    <a
      href={href}
      className={buttonClasses(variant, size, className)}
      onClick={handleClick}
      data-lit={variant === "primary" || undefined}
      {...rest}
    >
      {children}
      {shortcut ? (
        <kbd className="ui-kbd" aria-hidden="true">
          {shortcut}
        </kbd>
      ) : null}
    </a>
  );
}
