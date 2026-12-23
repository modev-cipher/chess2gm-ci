import { createContext } from "react";
import type { ConsistencySummary } from "../api/schemas";

/** This week's training days, for headers on screens that do not load them themselves. */
export const ConsistencyContext = createContext<ConsistencySummary | null>(
  null,
);
