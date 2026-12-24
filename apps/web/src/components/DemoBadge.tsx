import { isDemoOn, leaveDemo } from "../lib/demoMode";
import { CloseIcon } from "./Icons";

export function DemoBadge() {
  if (!import.meta.env.DEV || !isDemoOn()) return null;
  return (
    <button
      type="button"
      className="demo-badge"
      aria-label="Leave demo data"
      onClick={leaveDemo}
    >
      Demo
      <CloseIcon />
    </button>
  );
}
