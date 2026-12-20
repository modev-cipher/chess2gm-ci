import {
  DownVerdictIcon,
  FlatVerdictIcon,
  NoneVerdictIcon,
  PracticeVerdictIcon,
  UpVerdictIcon,
} from "./Icons";
import { Info } from "./Info";

export type VerdictKind = "up" | "down" | "flat" | "none" | "practice";

export interface VerdictData {
  kind: VerdictKind;
  word: string;
  note: string;
  tip?: string | undefined;
}

function VerdictShape({ kind }: { kind: VerdictKind }) {
  switch (kind) {
    case "up":
      return <UpVerdictIcon />;
    case "down":
      return <DownVerdictIcon />;
    case "flat":
      return <FlatVerdictIcon />;
    case "none":
      return <NoneVerdictIcon />;
    case "practice":
      return <PracticeVerdictIcon />;
  }
}

export function Verdict({ verdict }: { verdict: VerdictData }) {
  return (
    <div className={`verdict ${verdict.kind}`}>
      <VerdictShape kind={verdict.kind} />
      <b>{verdict.word}</b>
      <p>
        <span>{verdict.note}</span>
        {verdict.tip ? <Info text={verdict.tip} /> : null}
      </p>
    </div>
  );
}
