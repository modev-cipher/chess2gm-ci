import { useEffect, useState } from "react";
import { fetchProgression } from "../api/client";
import type { ConsistencySummary, SessionState } from "../api/schemas";
import type { FixturePreset } from "./router";

export function useConsistency(
  session: SessionState,
  fixturePreset: FixturePreset | null,
): ConsistencySummary | null {
  const [consistency, setConsistency] = useState<ConsistencySummary | null>(
    null,
  );

  useEffect(() => {
    let active = true;
    const controller = new AbortController();

    async function load() {
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../dev/fixtures");
        if (active) {
          setConsistency(
            fixturePreset === "guest" ? null : fx.FIXTURE_CONSISTENCY,
          );
        }
        return;
      }
      if (session.kind !== "ACCOUNT") {
        setConsistency(null);
        return;
      }
      try {
        const progression = await fetchProgression(controller.signal);
        if (active) setConsistency(progression.consistency);
      } catch {
        if (active) setConsistency(null);
      }
    }

    void load();
    return () => {
      active = false;
      controller.abort();
    };
  }, [session.kind, fixturePreset]);

  return consistency;
}
