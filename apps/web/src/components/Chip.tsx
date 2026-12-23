import type { ReactNode } from "react";
import { RepeatIcon } from "./Icons";

export type ChipVariant = "default" | "side" | "side-black" | "review";

export function Chip({
  variant = "default",
  className,
  children,
}: {
  variant?: ChipVariant | undefined;
  className?: string | undefined;
  children: ReactNode;
}) {
  const classes = ["t-chip"];
  if (variant === "side") classes.push("side");
  else if (variant === "side-black") classes.push("side", "black");
  else if (variant === "review") classes.push("review");
  if (className) classes.push(className);
  return <span className={classes.join(" ")}>{children}</span>;
}

export function KindChip({ kind }: { kind: "New" | "Review" }) {
  if (kind === "Review") {
    return (
      <Chip variant="review">
        <RepeatIcon />
        Review
      </Chip>
    );
  }
  return <Chip>New</Chip>;
}
