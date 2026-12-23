import type { ReactNode } from "react";
import { TileIcon, type TileIconName } from "./Icons";

export function Tile({ icon }: { icon: TileIconName }) {
  return (
    <span className="t-tile" aria-hidden="true">
      <TileIcon name={icon} />
    </span>
  );
}

export function MiniBoard() {
  return <span className="t-mini" aria-hidden="true" />;
}

export function Row({
  visual,
  title,
  sub,
  trailing,
  data = false,
  middle,
}: {
  visual?: ReactNode | undefined;
  title: string;
  sub?: string | undefined;
  trailing?: ReactNode | undefined;
  data?: boolean | undefined;
  middle?: ReactNode | undefined;
}) {
  if (data) {
    return (
      <li className="t-row data">
        <b>{title}</b>
        {middle}
        {trailing}
      </li>
    );
  }
  return (
    <li className={visual ? "t-row" : "t-row bare"}>
      {visual}
      <div>
        <b>{title}</b>
        {sub ? <span className="t-sub">{sub}</span> : null}
      </div>
      {trailing}
    </li>
  );
}

export function Rows({
  ruled = false,
  children,
}: {
  ruled?: boolean | undefined;
  children: ReactNode;
}) {
  return <ul className={ruled ? "t-rows rows-ruled" : "t-rows"}>{children}</ul>;
}
