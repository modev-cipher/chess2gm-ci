# Mobile foundation

Tauri 2 shell using the shared React/Vite frontend; this is an application scaffold, not a verified Android/iOS release. No Stockfish or Maia assets are bundled. No native storage or engine commands are registered yet. The pure Rust domain is a dependency for subsequent native adapters.

From the workspace root, run `npm run build:mobile-ui`, then `npm run dev --workspace @chess2gm/mobile` for the native development shell where host prerequisites exist. Run the shared API separately with `npm run dev:api`; a physical phone needs a reachable development API and explicit origin/CSP/network configuration. The core app does not assume that a phone's localhost is the development computer.

The production CSP intentionally has no remote API origin until hosting is selected. Do not widen it to arbitrary origins. Android/iOS generation, packaging, application ID/signing, native persistence, auth/deep links and actual device lifecycle/accessibility acceptance are pending. The browser fixture suite does not close those gates.
