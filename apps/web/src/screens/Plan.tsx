import { useEffect, useRef, useState } from "react";
import {
  ApiClientError,
  createBillingPortal,
  createCheckout,
  fetchBillingPlans,
  fetchEntitlement,
  makeCommandKey,
} from "../api/client";
import type {
  BillingPlan,
  EntitlementView,
  SessionState,
} from "../api/schemas";
import { AppBar } from "../components/AppBar";
import { Panel, SheetLayout } from "../components/Layout";
import { List, ListRow } from "../components/ListRow";
import { PageHead } from "../components/PageParts";
import { Button } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { LockIcon } from "../components/Icons";
import { isSafeExternalRedirectUrl } from "../components/SignInSheet";
import { formatLongDate, formatPlanPrice, pluralize } from "../lib/format";
import { type FixturePreset } from "../lib/router";

const PRO_TRAINING = [
  { feature: "benchmarks", label: "unseen tests" },
  { feature: "adaptiveQueues", label: "adaptive plans" },
  { feature: "playOut", label: "play-outs" },
  { feature: "recall", label: "opening recall" },
] as const;

function sourceLabel(source: string): string {
  switch (source) {
    case "SUBSCRIPTION":
      return "Subscription";
    case "ACCESS_GRANT":
      return "Access granted";
    case "GRACE_PERIOD":
      return "Grace period";
    default:
      return "Default plan";
  }
}

export function Plan({
  session,
  search,
  fixturePreset,
  onSignIn,
  onSignOut,
}: {
  session: SessionState;
  search: string;
  fixturePreset: FixturePreset | null;
  onSignIn: () => void;
  onSignOut: () => Promise<void>;
}) {
  const [entitlement, setEntitlement] = useState<EntitlementView | null>(null);
  const [plans, setPlans] = useState<BillingPlan[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busyPlan, setBusyPlan] = useState<string | null>(null);
  const [busyPortal, setBusyPortal] = useState(false);
  const [reloadTick, setReloadTick] = useState(0);
  const checkoutKeyRef = useRef<{ planKey: string; key: string } | null>(null);

  useEffect(() => {
    let active = true;
    const controller = new AbortController();

    async function load() {
      setLoading(true);
      setError(null);
      if (import.meta.env.DEV && fixturePreset) {
        const fx = await import("../dev/fixtures");
        if (!active) return;
        const data = fx.getFixturePlanData(fixturePreset);
        setPlans(data.plans);
        setEntitlement(data.entitlement);
        setLoading(false);
        return;
      }

      try {
        const [planList, ent] = await Promise.all([
          fetchBillingPlans(controller.signal),
          session.kind === "SIGNED_OUT"
            ? Promise.resolve(null)
            : fetchEntitlement(controller.signal).catch((err: unknown) => {
                if (err instanceof ApiClientError && err.status === 401) {
                  return null;
                }
                throw err;
              }),
        ]);
        if (!active) return;
        setPlans(planList);
        setEntitlement(ent);
      } catch (err) {
        if (!active || controller.signal.aborted) return;
        setError(
          err instanceof ApiClientError
            ? err.message
            : "Could not load plan details.",
        );
      } finally {
        if (active) setLoading(false);
      }
    }

    void load();
    return () => {
      active = false;
      controller.abort();
    };
  }, [session.kind, fixturePreset, reloadTick]);

  const handleCheckout = async (planKey: string) => {
    setNotice(null);
    if (session.kind !== "ACCOUNT") {
      onSignIn();
      return;
    }
    if (session.guestDecisionPending) {
      setNotice(
        "Resolve your guest practice decision first before subscribing.",
      );
      return;
    }
    if (checkoutKeyRef.current?.planKey !== planKey) {
      checkoutKeyRef.current = {
        planKey,
        key: makeCommandKey(`checkout-${planKey}`),
      };
    }
    setBusyPlan(planKey);
    try {
      const successUrl = `${window.location.origin}/plan`;
      const res = await createCheckout({
        planKey,
        idempotencyKey: checkoutKeyRef.current.key,
        successUrl,
      });
      if (res.checkoutUrl) {
        if (!isSafeExternalRedirectUrl(res.checkoutUrl)) {
          checkoutKeyRef.current = null;
          setNotice("Checkout URL was rejected by security policy.");
          return;
        }
        checkoutKeyRef.current = null;
        window.location.assign(res.checkoutUrl);
        return;
      }
      setNotice(
        "Checkout session created, but no checkout URL was returned by the server.",
      );
    } catch (err) {
      if (
        err instanceof ApiClientError &&
        !err.retryable &&
        err.status >= 400 &&
        err.status < 500
      ) {
        checkoutKeyRef.current = null;
      }
      if (err instanceof ApiClientError && err.code === "ACCOUNT_REQUIRED") {
        onSignIn();
      } else {
        setNotice(
          err instanceof ApiClientError
            ? err.message
            : "Could not start checkout right now.",
        );
      }
    } finally {
      setBusyPlan(null);
    }
  };

  const handlePortal = async () => {
    setNotice(null);
    setBusyPortal(true);
    try {
      const res = await createBillingPortal();
      if (!isSafeExternalRedirectUrl(res.portalUrl)) {
        setNotice("Billing portal URL was rejected by security policy.");
        return;
      }
      window.location.assign(res.portalUrl);
    } catch (err) {
      setNotice(
        err instanceof ApiClientError
          ? err.message
          : "Could not open the billing portal right now.",
      );
    } finally {
      setBusyPortal(false);
    }
  };

  const isPro = entitlement?.tier === "PRO";
  const includedProCount = PRO_TRAINING.filter(
    ({ feature }) => entitlement?.features[feature],
  ).length;

  const usagePanel = entitlement ? (
    <Panel
      id="pl-now"
      title={isPro ? "You’re on Pro" : "You’re on Free"}
      aside={
        isPro ? (
          <Button
            size="sm"
            disabled={busyPortal}
            onClick={() => void handlePortal()}
          >
            {busyPortal ? "Opening…" : "Manage subscription"}
          </Button>
        ) : session.kind === "GUEST" ? (
          <Button size="sm" onClick={onSignIn}>
            Sign in to upgrade
          </Button>
        ) : null
      }
    >
      <p className="pn-note">
        {entitlement.currentPeriodEnd
          ? `${entitlement.cancelAtPeriodEnd ? "Ends" : "Renews"} ${formatLongDate(new Date(entitlement.currentPeriodEnd))}`
          : sourceLabel(entitlement.source)}
      </p>
      <List>
        <ListRow
          title="Checked positions"
          value={
            entitlement.features.dailyAuditLimit > 0
              ? `${entitlement.features.dailyAuditsUsed} of ${entitlement.features.dailyAuditLimit} today`
              : `${entitlement.features.dailyAuditsUsed} used, no limit`
          }
        />
        <ListRow
          title="Immediate feedback"
          sub="Positions checked while you wait"
          value={`${entitlement.features.dailyImmediateLimit} a day`}
        />
        <ListRow
          title="Game imports"
          sub={`Up to ${pluralize(entitlement.features.maxImportGames, "game", "games")} each`}
          value={`${entitlement.features.dailyImportsUsed} of ${entitlement.features.dailyImportsLimit} today`}
        />
        <ListRow
          title="Games analyzed"
          sub="To find your moments"
          value={`${entitlement.features.gameAnalysisMonthlyLimit} a month`}
        />
        <ListRow
          title="Pro training"
          sub={PRO_TRAINING.filter(
            ({ feature }) =>
              includedProCount === 0 || entitlement.features[feature],
          )
            .map(({ label }) => label)
            .join(", ")
            .replace(/^./, (first) => first.toUpperCase())}
          value={
            includedProCount === 0
              ? "With Pro"
              : includedProCount === PRO_TRAINING.length
                ? "Included"
                : `${includedProCount} of ${PRO_TRAINING.length}`
          }
        />
      </List>
    </Panel>
  ) : (
    <Panel id="pl-now" title="No active session">
      <p className="pn-note">
        Sign in to see your current usage and manage a plan.
      </p>
      <Button variant="primary" onClick={onSignIn}>
        Sign in
      </Button>
    </Panel>
  );

  const pricePanel = (
    <Panel id="pl-price" title={isPro ? "What Pro costs" : "Go Pro"}>
      {plans.length === 0 ? (
        <p className="pn-note">Pro is not on sale yet.</p>
      ) : (
        plans.map((plan, index) => {
          const isAnnual = plan.cadence.toUpperCase() === "ANNUAL";
          return (
            <div key={plan.planKey} className="pl-buy">
              <div>
                <h3 className="sr-only">{isAnnual ? "Annual" : "Monthly"}</h3>
                <p className="pl-price">
                  {formatPlanPrice(plan.amountCents, plan.currency)}
                  <small>{isAnnual ? "a year" : "a month"}</small>
                </p>
                <p className="pn-note">
                  {isAnnual
                    ? `${formatPlanPrice(Math.round(plan.amountCents / 12), plan.currency)} a month, billed once a year.`
                    : "Cancel whenever you like."}
                </p>
              </div>
              {isPro ? null : (
                <Button
                  variant={index === 0 ? "primary" : "default"}
                  disabled={busyPlan !== null}
                  onClick={() => void handleCheckout(plan.planKey)}
                >
                  {session.kind !== "ACCOUNT" ? (
                    <>
                      <LockIcon /> Sign in to subscribe
                    </>
                  ) : busyPlan === plan.planKey ? (
                    "Opening checkout…"
                  ) : (
                    `Choose ${plan.cadence.toLowerCase()}`
                  )}
                </Button>
              )}
            </div>
          );
        })
      )}
    </Panel>
  );

  return (
    <div className="scr sb-page co-page">
      <AppBar
        variant="app"
        current="plan"
        session={session}
        search={search}
        onSignIn={onSignIn}
        onSignOut={() => void onSignOut()}
      />

      {notice ? (
        <div className="notice-bar" role="status">
          <p>{notice}</p>
        </div>
      ) : null}

      <main className="sb-main">
        <PageHead title="Plan" />

        {loading ? (
          <p role="status" aria-busy="true">
            <span className="sr-only">Loading plan and usage…</span>
          </p>
        ) : error ? (
          <ErrorState
            title="Could not load Plan"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : (
          <SheetLayout lead="main" side={pricePanel}>
            {usagePanel}
          </SheetLayout>
        )}
      </main>
    </div>
  );
}
