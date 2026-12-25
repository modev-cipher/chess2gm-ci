import geistLicense from "../../styles/fonts/geist/OFL.txt?url";
import literataLicense from "../../styles/fonts/literata/OFL.txt?url";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Button, LinkButton } from "../../components/Button";
import { Choice } from "../../components/Controls";
import { buildAppHref } from "../../lib/router";

interface EngineArtifactMeta {
  name: string | null;
  sha256: string | null;
  bytes: number | null;
}

interface EngineNotice {
  id: string;
  label: string;
  path: string;
  evidencePath?: string | null;
  status: string;
  scope: string;
  target?: string | null;
  release?: string | null;
  sourceCommit?: string | null;
  binary?: EngineArtifactMeta;
  network?: EngineArtifactMeta;
  license: string | null;
  noticeUrl?: string | null;
  sourceUrl?: string | null;
  sourceOffer: string | null;
  note?: string | null;
}

interface OptionalArtifactNotice {
  id: string;
  label: string;
  path: string;
  status: string;
  license: string | null;
  note: string | null;
}

interface AssetNotice {
  path: string;
  publicPath: string;
  category: string;
  origin: string;
  license: string;
  status: string;
  bytes: number;
  sha256: string;
}

interface FontNotice {
  family: string;
  path: string;
  declaredIn: string;
  format: string | null;
  weight: string | null;
  bytes: number | null;
  sha256: string | null;
  licenseFile: string | null;
  license: string | null;
  copyright: string | null;
  status: string;
  note: string | null;
}

interface WorkspaceNotice {
  name: string;
  version: string;
  ecosystem: string;
  status: string;
  license: string | null;
}

interface NpmNotice {
  name: string;
  version: string;
  path: string;
  license: string | null;
  dev: boolean;
  optional: boolean;
  status: string;
}

interface CargoNotice {
  name: string;
  version: string;
  license: string | null;
  status: string;
}

interface NoticesManifest {
  schemaVersion: number;
  disclaimer: string;
  summary: {
    npmDependencies: number;
    npmRuntimeDependencies: number;
    npmDevDependencies: number;
    npmWorkspaces: number;
    cargoDependencies: number;
    cargoResolvedDependencies: number;
    cargoUnresolvedOfflineDependencies: number;
    cargoWorkspaces: number;
    engineStatus: string;
    absentOptionalLocks: number;
    originalAssets: number;
    selfHostedFonts: number;
    unrecordedFontLicenses: number;
  };
  engine: EngineNotice;
  optionalArtifacts: OptionalArtifactNotice[];
  assets: {
    source: string;
    status: string;
    items: AssetNotice[];
  };
  fonts: {
    items: FontNotice[];
    systemFallbackNote: string;
  };
  firstParty: {
    npmWorkspaces: WorkspaceNotice[];
    cargoWorkspaces: WorkspaceNotice[];
  };
  npm: NpmNotice[];
  cargo: {
    status: string;
    resolution: {
      mode: string;
      target: string | null;
      resolvedCount: number;
      unresolvedCount: number;
      note: string;
    };
    dependencies: CargoNotice[];
  };
  validation: {
    ok: boolean;
    errors: string[];
  };
}

type EcosystemFilter = "all" | "cargo" | "npm";

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isNullableString(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function isNullableFiniteNumber(value: unknown): value is number | null {
  return value === null || isFiniteNumber(value);
}

function isEngineArtifactMeta(value: unknown): value is EngineArtifactMeta {
  return (
    isRecord(value) &&
    isNullableString(value.name) &&
    isNullableString(value.sha256) &&
    isNullableFiniteNumber(value.bytes)
  );
}

function isWorkspaceNotice(value: unknown): value is WorkspaceNotice {
  return (
    isRecord(value) &&
    typeof value.name === "string" &&
    typeof value.version === "string" &&
    typeof value.ecosystem === "string" &&
    typeof value.status === "string" &&
    isNullableString(value.license)
  );
}

/** The licence texts ship with the app, because the fonts do. */
const FONT_LICENSES: Readonly<Record<string, string>> = {
  "apps/web/src/styles/fonts/geist/OFL.txt": geistLicense,
  "apps/web/src/styles/fonts/literata/OFL.txt": literataLicense,
};

function FontLicense({ font }: { font: FontNotice }) {
  const href = font.licenseFile ? FONT_LICENSES[font.licenseFile] : undefined;
  if (!href) return null;
  return (
    <div className="ab-hash">
      {font.copyright}{" "}
      <a href={href} target="_blank" rel="noreferrer">
        {font.license ?? "License"}
      </a>
    </div>
  );
}

function isNoticesManifest(value: unknown): value is NoticesManifest {
  if (!isRecord(value)) return false;
  if (
    !isFiniteNumber(value.schemaVersion) ||
    typeof value.disclaimer !== "string"
  ) {
    return false;
  }

  const summary = value.summary;
  if (
    !isRecord(summary) ||
    !isFiniteNumber(summary.npmDependencies) ||
    !isFiniteNumber(summary.npmRuntimeDependencies) ||
    !isFiniteNumber(summary.npmDevDependencies) ||
    !isFiniteNumber(summary.npmWorkspaces) ||
    !isFiniteNumber(summary.cargoDependencies) ||
    !isFiniteNumber(summary.cargoResolvedDependencies) ||
    !isFiniteNumber(summary.cargoUnresolvedOfflineDependencies) ||
    !isFiniteNumber(summary.cargoWorkspaces) ||
    typeof summary.engineStatus !== "string" ||
    !isFiniteNumber(summary.absentOptionalLocks) ||
    !isFiniteNumber(summary.originalAssets) ||
    !isFiniteNumber(summary.selfHostedFonts) ||
    !isFiniteNumber(summary.unrecordedFontLicenses)
  ) {
    return false;
  }

  const engine = value.engine;
  if (
    !isRecord(engine) ||
    typeof engine.id !== "string" ||
    typeof engine.label !== "string" ||
    typeof engine.path !== "string" ||
    typeof engine.status !== "string" ||
    typeof engine.scope !== "string" ||
    !isNullableString(engine.license) ||
    !(engine.sourceOffer === null || typeof engine.sourceOffer === "string") ||
    (engine.binary !== undefined && !isEngineArtifactMeta(engine.binary)) ||
    (engine.network !== undefined && !isEngineArtifactMeta(engine.network))
  ) {
    return false;
  }

  if (
    !Array.isArray(value.optionalArtifacts) ||
    !value.optionalArtifacts.every(
      (item) =>
        isRecord(item) &&
        typeof item.id === "string" &&
        typeof item.label === "string" &&
        typeof item.path === "string" &&
        typeof item.status === "string" &&
        isNullableString(item.license) &&
        isNullableString(item.note),
    )
  ) {
    return false;
  }

  const assets = value.assets;
  if (
    !isRecord(assets) ||
    typeof assets.source !== "string" ||
    typeof assets.status !== "string" ||
    !Array.isArray(assets.items) ||
    !assets.items.every(
      (item) =>
        isRecord(item) &&
        typeof item.path === "string" &&
        typeof item.publicPath === "string" &&
        typeof item.category === "string" &&
        typeof item.origin === "string" &&
        typeof item.license === "string" &&
        typeof item.status === "string" &&
        isFiniteNumber(item.bytes) &&
        typeof item.sha256 === "string",
    )
  ) {
    return false;
  }

  const fonts = value.fonts;
  if (
    !isRecord(fonts) ||
    typeof fonts.systemFallbackNote !== "string" ||
    !Array.isArray(fonts.items) ||
    !fonts.items.every(
      (item) =>
        isRecord(item) &&
        typeof item.family === "string" &&
        typeof item.path === "string" &&
        typeof item.declaredIn === "string" &&
        isNullableString(item.format) &&
        isNullableString(item.weight) &&
        isNullableFiniteNumber(item.bytes) &&
        isNullableString(item.sha256) &&
        isNullableString(item.copyright) &&
        isNullableString(item.licenseFile) &&
        isNullableString(item.license) &&
        typeof item.status === "string" &&
        isNullableString(item.note),
    )
  ) {
    return false;
  }

  const firstParty = value.firstParty;
  if (
    !isRecord(firstParty) ||
    !Array.isArray(firstParty.npmWorkspaces) ||
    !firstParty.npmWorkspaces.every(isWorkspaceNotice) ||
    !Array.isArray(firstParty.cargoWorkspaces) ||
    !firstParty.cargoWorkspaces.every(isWorkspaceNotice)
  ) {
    return false;
  }

  if (
    !Array.isArray(value.npm) ||
    !value.npm.every(
      (dep) =>
        isRecord(dep) &&
        typeof dep.name === "string" &&
        typeof dep.version === "string" &&
        typeof dep.path === "string" &&
        isNullableString(dep.license) &&
        typeof dep.dev === "boolean" &&
        typeof dep.optional === "boolean" &&
        typeof dep.status === "string",
    )
  ) {
    return false;
  }

  const cargo = value.cargo;
  if (
    !isRecord(cargo) ||
    typeof cargo.status !== "string" ||
    !isRecord(cargo.resolution) ||
    typeof cargo.resolution.mode !== "string" ||
    !isNullableString(cargo.resolution.target) ||
    !isFiniteNumber(cargo.resolution.resolvedCount) ||
    !isFiniteNumber(cargo.resolution.unresolvedCount) ||
    typeof cargo.resolution.note !== "string" ||
    !Array.isArray(cargo.dependencies) ||
    !cargo.dependencies.every(
      (dep) =>
        isRecord(dep) &&
        typeof dep.name === "string" &&
        typeof dep.version === "string" &&
        isNullableString(dep.license) &&
        typeof dep.status === "string",
    )
  ) {
    return false;
  }

  const validation = value.validation;
  if (
    !isRecord(validation) ||
    typeof validation.ok !== "boolean" ||
    !Array.isArray(validation.errors) ||
    !validation.errors.every((item) => typeof item === "string")
  ) {
    return false;
  }

  return true;
}

function safeHttpsUrl(raw: string | null | undefined): string | null {
  if (!raw) return null;
  try {
    const parsed = new URL(raw);
    return parsed.protocol === "https:" ? parsed.toString() : null;
  } catch {
    return null;
  }
}

function formatBytes(bytes: number | null | undefined): string {
  if (typeof bytes !== "number" || !Number.isFinite(bytes)) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

function statusLabel(status: string): string {
  switch (status) {
    case "ABSENT":
      return "Absent";
    case "ALLOWED":
      return "Allowed";
    case "UNRESOLVED_OFFLINE":
      return "Unresolved offline";
    case "LICENSE_UNRECORDED":
      return "License unrecorded";
    case "LICENSE_FILE_PRESENT":
      return "License file present";
    case "MISSING_FILE":
      return "Missing file";
    case "FIRST_PARTY":
      return "First-party";
    default:
      return status;
  }
}

export function AboutScreen({ search }: { search: string }) {
  const [manifest, setManifest] = useState<NoticesManifest | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<EcosystemFilter>("all");

  const loadNotices = useCallback(async (signal?: AbortSignal) => {
    setLoading(true);
    setError(null);
    try {
      const response = await fetch("/notices.json", {
        ...(signal ? { signal } : {}),
        headers: { Accept: "application/json" },
      });
      if (!response.ok) {
        throw new Error(`Could not load notices (${response.status}).`);
      }
      const data: unknown = await response.json();
      if (!isNoticesManifest(data)) {
        throw new Error("Notices manifest format was unexpected.");
      }
      if (!signal?.aborted) {
        setManifest(data);
      }
    } catch (err) {
      if (signal?.aborted) return;
      setError(
        err instanceof Error
          ? err.message
          : "Could not load software notices right now.",
      );
    } finally {
      if (!signal?.aborted) {
        setLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    void loadNotices(controller.signal);
    return () => controller.abort();
  }, [loadNotices]);

  const normalizedQuery = query.trim().toLowerCase();

  const filteredCargo = useMemo(() => {
    if (!manifest || filter === "npm") return [];
    if (!normalizedQuery) return manifest.cargo.dependencies;
    return manifest.cargo.dependencies.filter((dep) => {
      const hay =
        `${dep.name} ${dep.version} ${dep.license ?? ""} ${dep.status}`.toLowerCase();
      return hay.includes(normalizedQuery);
    });
  }, [manifest, filter, normalizedQuery]);

  const filteredNpm = useMemo(() => {
    if (!manifest || filter === "cargo") return [];
    if (!normalizedQuery) return manifest.npm;
    return manifest.npm.filter((dep) => {
      const scope = dep.dev ? "dev" : "runtime";
      const hay =
        `${dep.name} ${dep.version} ${dep.license ?? ""} ${scope}`.toLowerCase();
      return hay.includes(normalizedQuery);
    });
  }, [manifest, filter, normalizedQuery]);

  const engineReleaseUrl = safeHttpsUrl(manifest?.engine.release);
  const engineNoticeUrl = safeHttpsUrl(manifest?.engine.noticeUrl);
  const engineSourceUrl = safeHttpsUrl(manifest?.engine.sourceUrl);
  const totalMatched = filteredCargo.length + filteredNpm.length;

  return (
    <section
      className="ab-page"
      aria-labelledby="about-heading"
      data-testid="about-screen"
    >
      <header className="co-head ui-head">
        <div>
          <h1 id="about-heading" className="co-h1 ui-h1">
            About &amp; notices
          </h1>
          <p className="co-sub">
            Factual inventory of chess2gm’s server-only engine, original board
            and piece artwork, self-hosted fonts, and third-party software.
          </p>
          <p className="ab-disclaimer">
            {manifest?.disclaimer ??
              "Generated inventory sourced from lock files and apps/web/public/ASSETS.md. This output is factual metadata only and is not legal advice or legal clearance."}
          </p>
        </div>
        <div className="co-tool">
          <LinkButton size="sm" href={buildAppHref("/settings", search)}>
            Back to Settings
          </LinkButton>
        </div>
      </header>

      {error ? (
        <div className="co-card" role="alert" data-testid="about-error">
          <h2 className="ab-card-title">Could not load notices</h2>
          <p className="ab-card-sub">{error}</p>
          <div className="row-actions mt-12">
            <Button size="sm" onClick={() => void loadNotices()}>
              Try again
            </Button>
          </div>
        </div>
      ) : null}

      {loading ? (
        <div
          className="co-card"
          role="status"
          aria-busy="true"
          data-testid="about-loading"
        >
          <p className="co-line">Loading notices manifest…</p>
        </div>
      ) : null}

      {manifest ? (
        <div className="ab-stack">
          <div className="ab-stats" aria-label="Inventory summary">
            <div className="ab-stat">
              <div className="ab-stat-v">
                {manifest.summary.cargoResolvedDependencies}/
                {manifest.summary.cargoDependencies}
              </div>
              <div className="ab-stat-l">Cargo crates resolved offline</div>
            </div>
            <div className="ab-stat">
              <div className="ab-stat-v">
                {manifest.summary.npmDependencies}
              </div>
              <div className="ab-stat-l">
                npm packages ({manifest.summary.npmRuntimeDependencies} runtime)
              </div>
            </div>
            <div className="ab-stat">
              <div className="ab-stat-v">{manifest.summary.originalAssets}</div>
              <div className="ab-stat-l">Original SVG board &amp; pieces</div>
            </div>
            <div className="ab-stat">
              <div className="ab-stat-v">
                {manifest.summary.absentOptionalLocks}
              </div>
              <div className="ab-stat-l">Optional lock files absent</div>
            </div>
          </div>

          <section
            className="co-card"
            aria-labelledby="about-engine-heading"
            data-testid="about-engine-section"
          >
            <div className="ab-card-head">
              <div>
                <h2 id="about-engine-heading" className="ab-card-title">
                  {manifest.engine.label}
                </h2>
                <p className="ab-card-sub">
                  Pinned server-side chess engine from{" "}
                  <code className="ab-mono">{manifest.engine.path}</code>. Not
                  bundled in web or mobile client artifacts.
                </p>
              </div>
              <div className="ab-badges">
                <span className="ab-badge ab-badge-server">
                  {manifest.engine.scope === "SERVER_ONLY"
                    ? "Server-only"
                    : manifest.engine.scope}
                </span>
                {manifest.engine.license ? (
                  <span className="ab-badge">{manifest.engine.license}</span>
                ) : null}
                <span className="ab-badge">
                  {statusLabel(manifest.engine.status)}
                </span>
              </div>
            </div>

            {manifest.engine.status === "ABSENT" ? (
              <p className="ab-note">
                {manifest.engine.note ?? "Engine lock file is absent."}
              </p>
            ) : (
              <>
                <dl className="ab-dl">
                  <dt>Target</dt>
                  <dd className="ab-mono">{manifest.engine.target ?? "—"}</dd>

                  <dt>Binary SHA-256</dt>
                  <dd>
                    <span className="ab-hash">
                      {manifest.engine.binary?.sha256 ?? "—"}
                    </span>{" "}
                    <span className="ab-mono">
                      ({formatBytes(manifest.engine.binary?.bytes)})
                    </span>
                  </dd>

                  <dt>Network</dt>
                  <dd>
                    <div className="ab-mono">
                      {manifest.engine.network?.name ?? "—"} (
                      {formatBytes(manifest.engine.network?.bytes)})
                    </div>
                    <div className="ab-hash">
                      {manifest.engine.network?.sha256 ?? "—"}
                    </div>
                  </dd>

                  {manifest.engine.sourceCommit ? (
                    <>
                      <dt>Source commit</dt>
                      <dd className="ab-hash">
                        {manifest.engine.sourceCommit}
                      </dd>
                    </>
                  ) : null}
                </dl>

                {manifest.engine.sourceOffer ? (
                  <div className="ab-callout">
                    <strong>Corresponding-source offer</strong>
                    <span>{manifest.engine.sourceOffer}</span>
                  </div>
                ) : null}

                {engineReleaseUrl || engineNoticeUrl || engineSourceUrl ? (
                  <div className="ab-links">
                    {engineReleaseUrl ? (
                      <a
                        className="ab-link"
                        href={engineReleaseUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                      >
                        Upstream release
                      </a>
                    ) : null}
                    {engineNoticeUrl ? (
                      <a
                        className="ab-link"
                        href={engineNoticeUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                      >
                        Upstream GPL notice (Copying.txt)
                      </a>
                    ) : null}
                    {engineSourceUrl ? (
                      <a
                        className="ab-link"
                        href={engineSourceUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                      >
                        Corresponding source tree
                      </a>
                    ) : null}
                  </div>
                ) : null}
              </>
            )}
          </section>

          <section
            className="co-card"
            aria-labelledby="about-optional-heading"
            data-testid="about-optional-section"
          >
            <div className="ab-card-head">
              <div>
                <h2 id="about-optional-heading" className="ab-card-title">
                  Optional artifacts
                </h2>
                <p className="ab-card-sub">
                  Optional external data or model locks checked during notice
                  generation.
                </p>
              </div>
            </div>
            <ul className="ab-opt-list">
              {manifest.optionalArtifacts.map((item) => (
                <li key={item.id} className="ab-opt-item">
                  <div className="ab-opt-main">
                    <b>{item.label}</b>
                    <small>
                      <code className="ab-mono">{item.path}</code>
                      {item.note ? ` — ${item.note}` : ""}
                      {item.license ? ` — License: ${item.license}` : ""}
                    </small>
                  </div>
                  <span
                    className={
                      item.status === "ABSENT"
                        ? "ab-badge ab-badge-warn"
                        : "ab-badge ab-badge-ok"
                    }
                  >
                    {statusLabel(item.status)}
                  </span>
                </li>
              ))}
            </ul>
          </section>

          <section
            className="co-card"
            aria-labelledby="about-assets-heading"
            data-testid="about-assets-section"
          >
            <div className="ab-card-head">
              <div>
                <h2 id="about-assets-heading" className="ab-card-title">
                  Artwork &amp; self-hosted fonts
                </h2>
                <p className="ab-card-sub">
                  {manifest.assets.items.length} original SVG board and piece
                  assets sourced from{" "}
                  <code className="ab-mono">{manifest.assets.source}</code>,
                  plus {manifest.fonts.items.length} self-hosted font file(s).
                </p>
              </div>
            </div>

            <div className="ab-table-wrap">
              <table className="ab-table">
                <thead>
                  <tr>
                    <th>Font family</th>
                    <th>File</th>
                    <th>Size</th>
                    <th>Status</th>
                  </tr>
                </thead>
                <tbody>
                  {manifest.fonts.items.map((font) => (
                    <tr key={font.path}>
                      <td>
                        {font.family}
                        <FontLicense font={font} />
                      </td>
                      <td>
                        <div className="ab-mono">{font.path}</div>
                        <div className="ab-hash">
                          {font.sha256 ? `sha256:${font.sha256}` : "—"}
                        </div>
                      </td>
                      <td className="ab-mono">{formatBytes(font.bytes)}</td>
                      <td>
                        <span
                          className={
                            font.status === "LICENSE_UNRECORDED" ||
                            font.status === "MISSING_FILE"
                              ? "ab-badge ab-badge-warn"
                              : "ab-badge ab-badge-ok"
                          }
                        >
                          {statusLabel(font.status)}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p className="ab-note">{manifest.fonts.systemFallbackNote}</p>
            {manifest.fonts.items.map((font) =>
              font.note ? (
                <p key={`${font.path}-note`} className="ab-note">
                  <code className="ab-mono">{font.path}</code>: {font.note}
                </p>
              ) : null,
            )}

            <details className="ab-details">
              <summary>
                Show all {manifest.assets.items.length} original board &amp;
                piece SVG assets
              </summary>
              <div className="ab-table-wrap">
                <table className="ab-table">
                  <thead>
                    <tr>
                      <th>Asset</th>
                      <th>Category</th>
                      <th>Origin</th>
                      <th>License</th>
                      <th>Size</th>
                    </tr>
                  </thead>
                  <tbody>
                    {manifest.assets.items.map((asset) => (
                      <tr key={asset.path}>
                        <td className="ab-mono">{asset.publicPath}</td>
                        <td>{asset.category}</td>
                        <td>{asset.origin}</td>
                        <td>{asset.license}</td>
                        <td className="ab-mono">{formatBytes(asset.bytes)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </details>
          </section>

          <section
            className="co-card"
            aria-labelledby="about-software-heading"
            data-testid="about-software-section"
          >
            <div className="ab-card-head">
              <div>
                <h2 id="about-software-heading" className="ab-card-title">
                  Third-party software
                </h2>
                <p className="ab-card-sub">{manifest.cargo.resolution.note}</p>
              </div>
            </div>

            <div className="ab-toolbar">
              <input
                type="search"
                className="ab-search"
                value={query}
                placeholder="Search packages"
                aria-label="Filter software notices"
                data-testid="about-software-search"
                onChange={(e) => setQuery(e.target.value)}
              />
              <Choice
                label="Filter by ecosystem"
                value={filter}
                onChange={setFilter}
                options={[
                  { value: "all", label: "All", testId: "about-filter-all" },
                  {
                    value: "cargo",
                    label: "Rust",
                    testId: "about-filter-cargo",
                  },
                  { value: "npm", label: "npm", testId: "about-filter-npm" },
                ]}
              />
            </div>

            <p className="ab-count" aria-live="polite">
              Showing {totalMatched} package{totalMatched === 1 ? "" : "s"}
              {filter !== "npm" ? ` (${filteredCargo.length} Cargo` : ""}
              {filter === "all" ? `, ${filteredNpm.length} npm)` : ""}
              {filter === "cargo" ? ")" : ""}
              {filter === "npm" ? ` (${filteredNpm.length} npm)` : ""}.
            </p>

            {totalMatched === 0 ? (
              <p className="ab-empty">No packages matched “{query.trim()}”.</p>
            ) : null}

            {filteredCargo.length > 0 ? (
              <div className="ab-group" data-testid="about-cargo-group">
                <h3 className="ab-group-h">
                  Rust / Cargo crates ({filteredCargo.length})
                </h3>
                <div className="ab-table-wrap">
                  <table className="ab-table">
                    <thead>
                      <tr>
                        <th>Crate</th>
                        <th>Version</th>
                        <th>License</th>
                        <th>Status</th>
                      </tr>
                    </thead>
                    <tbody>
                      {filteredCargo.map((dep) => (
                        <tr key={`${dep.name}@${dep.version}`}>
                          <td className="ab-mono">{dep.name}</td>
                          <td className="ab-mono">{dep.version}</td>
                          <td className="ab-mono">{dep.license ?? "—"}</td>
                          <td>
                            <span
                              className={
                                dep.status === "ALLOWED"
                                  ? "ab-badge ab-badge-ok"
                                  : "ab-badge ab-badge-warn"
                              }
                            >
                              {statusLabel(dep.status)}
                            </span>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : null}

            {filteredNpm.length > 0 ? (
              <div className="ab-group" data-testid="about-npm-group">
                <h3 className="ab-group-h">
                  npm packages ({filteredNpm.length})
                </h3>
                <div className="ab-table-wrap">
                  <table className="ab-table">
                    <thead>
                      <tr>
                        <th>Package</th>
                        <th>Version</th>
                        <th>Scope</th>
                        <th>License</th>
                      </tr>
                    </thead>
                    <tbody>
                      {filteredNpm.map((dep) => (
                        <tr key={dep.path}>
                          <td className="ab-mono">{dep.name}</td>
                          <td className="ab-mono">{dep.version}</td>
                          <td>{dep.dev ? "Dev" : "Runtime"}</td>
                          <td className="ab-mono">{dep.license ?? "—"}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : null}

            <details className="ab-details">
              <summary>
                First-party workspace packages (
                {manifest.firstParty.npmWorkspaces.length} npm,{" "}
                {manifest.firstParty.cargoWorkspaces.length} Cargo)
              </summary>
              <div className="ab-table-wrap">
                <table className="ab-table">
                  <thead>
                    <tr>
                      <th>Ecosystem</th>
                      <th>Package</th>
                      <th>Version</th>
                      <th>Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {[
                      ...manifest.firstParty.npmWorkspaces,
                      ...manifest.firstParty.cargoWorkspaces,
                    ].map((pkg) => (
                      <tr key={`${pkg.ecosystem}:${pkg.name}`}>
                        <td>{pkg.ecosystem}</td>
                        <td className="ab-mono">{pkg.name}</td>
                        <td className="ab-mono">{pkg.version}</td>
                        <td>
                          <span className="ab-badge">
                            {statusLabel(pkg.status)}
                          </span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </details>
          </section>
        </div>
      ) : null}
    </section>
  );
}
