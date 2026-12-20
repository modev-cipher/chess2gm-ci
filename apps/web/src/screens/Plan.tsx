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
import { Button } from "../components/Button";
import { ErrorState } from "../components/ErrorState";
import { CheckIcon, LockIcon } from "../components/Icons";
import { Info } from "../components/Info";
import { Row, Rows } from "../components/Row";
import { SectionHead } from "../components/SectionHead";
import { isSafeExternalRedirectUrl } from "../components/SignInSheet";
import { formatLongDate, formatPlanPrice, pluralize } from "../lib/format";
import { type FixturePreset } from "../lib/router";

function sourceLabel(source: string): string {
  switch (source) {
    case "SUBSCRIPTION":
      return "subscription";
    case "ACCESS_GRANT":
      return "access granted";
    case "GRACE_PERIOD":
      return "grace period";
    default:
      return "default plan";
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

  return (
    <div className="scr">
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

      <main className="t">
        <div className="t-head">
          <div>
            <span className="date">{formatLongDate(new Date())}</span>
            <h1>Plan</h1>
          </div>
          <p className="t-meta">
            Subscription &amp; usage{" "}
            <Info text="Pro lifts daily limits and unlocks unseen benchmark tests, adaptive queues, play-out, and opening recall." />
          </p>
        </div>

        {loading ? (
          <div className="state-box" role="status">
            <p>Loading plan and usage…</p>
          </div>
        ) : error ? (
          <ErrorState
            title="Could not load Plan"
            message={error}
            onRetry={() => setReloadTick((n) => n + 1)}
          />
        ) : (
          <>
            {entitlement ? (
              <section className="sec">
                <SectionHead
                  title="Current plan"
                  sub={
                    isPro ? `Pro, ${sourceLabel(entitlement.source)}` : "Free"
                  }
                />
                <Rows ruled>
                  <Row
                    title={isPro ? "Pro" : "Free"}
                    sub={
                      entitlement.currentPeriodEnd
                        ? `${entitlement.cancelAtPeriodEnd ? "Ends" : "Renews"} ${formatLongDate(new Date(entitlement.currentPeriodEnd))}`
                        : sourceLabel(entitlement.source)
                    }
                    trailing={
                      isPro ? (
                        <Button
                          variant="default"
                          disabled={busyPortal}
                          onClick={() => void handlePortal()}
                        >
                          {busyPortal ? "Opening…" : "Manage subscription"}
                        </Button>
                      ) : session.kind === "GUEST" ? (
                        <Button variant="quiet" onClick={onSignIn}>
                          Sign in to upgrade
                        </Button>
                      ) : null
                    }
                  />
                  <Row
                    title="Daily checked positions"
                    sub="Applies to first submissions and full audits"
                    trailing={
                      <span className="mono">
                        {entitlement.features.dailyAuditLimit > 0
                          ? `${entitlement.features.dailyAuditsUsed} / ${entitlement.features.dailyAuditLimit}`
                          : `${entitlement.features.dailyAuditsUsed} · Unlimited`}
                      </span>
                    }
                  />
                  <Row
                    title="Immediate feedback allowance"
                    sub="Runs per day with immediate review"
                    trailing={
                      <span className="mono">
                        {entitlement.features.dailyImmediateLimit} / day
                      </span>
                    }
                  />
                  <Row
                    title="Daily game imports"
                    sub={`Up to ${pluralize(entitlement.features.maxImportGames, "game", "games")} per import`}
                    trailing={
                      <span className="mono">
                        {entitlement.features.dailyImportsUsed} /{" "}
                        {entitlement.features.dailyImportsLimit}
                      </span>
                    }
                  />
                  <Row
                    title="Game analysis monthly cap"
                    sub="Engine analysis jobs queued across your games"
                    trailing={
                      <span className="mono">
                        {entitlement.features.gameAnalysisMonthlyLimit} / month
                      </span>
                    }
                  />
                  <Row
                    title="Pro training capabilities"
                    sub="Unseen benchmarks, adaptive queues, play-out, opening recall"
                    trailing={
                      <span className="mono">
                        {[
                          entitlement.features.benchmarks ? "Benchmarks" : null,
                          entitlement.features.adaptiveQueues ? "Queues" : null,
                          entitlement.features.playOut ? "Play-out" : null,
                          entitlement.features.recall ? "Recall" : null,
                        ]
                          .filter(Boolean)
                          .join(" · ") || "Free set only"}
                      </span>
                    }
                  />
                </Rows>
              </section>
            ) : (
              <section className="sec">
                <div className="state-box">
                  <h2>No active session</h2>
                  <p>Sign in to see your current usage and manage a plan.</p>
                  <Button variant="primary" onClick={onSignIn}>
                    Sign in
                  </Button>
                </div>
              </section>
            )}

            <section className="sec">
              <SectionHead
                title="Available plans"
                sub={
                  plans.length > 0
                    ? "Prices read directly from the billing catalog."
                    : "No active paid plans returned by the server."
                }
              />
              {plans.length > 0 ? (
                <div className="plans">
                  {plans.map((plan, index) => {
                    const price = formatPlanPrice(
                      plan.amountCents,
                      plan.currency,
                    );
                    const isMonthly =
                      plan.cadence.toUpperCase() === "MONTHLY" || index === 0;
                    const alreadyPro = isPro;
                    return (
                      <article key={plan.planKey} className="plan pro">
                        <h3>{plan.cadence}</h3>
                        <p className="price">
                          {price}
                          <small>
                            {plan.cadence.toUpperCase() === "ANNUAL"
                              ? "a year"
                              : "a month"}
                          </small>
                        </p>
                        <ul>
                          <li>
                            <CheckIcon />
                            <span>Adaptive training queues</span>
                          </li>
                          <li>
                            <CheckIcon />
                            <span>Unseen benchmark baseline &amp; retests</span>
                          </li>
                          <li>
                            <CheckIcon />
                            <span>Play-out &amp; opening recall drills</span>
                          </li>
                        </ul>
                        {alreadyPro ? (
                          <Button
                            variant="default"
                            disabled={busyPortal}
                            onClick={() => void handlePortal()}
                          >
                            {busyPortal ? "Opening…" : "Manage subscription"}
                          </Button>
                        ) : (
                          <Button
                            variant={isMonthly ? "primary" : "default"}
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
                      </article>
                    );
                  })}
                </div>
              ) : null}
            </section>
          </>
        )}
      </main>
    </div>
  );
}
