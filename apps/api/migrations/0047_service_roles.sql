-- T-023-02: Non-owner service roles, schema lockdown, pinned function search_path,
-- and SECURITY DEFINER hardening for workflow mutation functions.

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = 'c2gm_fn_owner') THEN
    CREATE ROLE c2gm_fn_owner NOLOGIN NOINHERIT;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = 'c2gm_api') THEN
    CREATE ROLE c2gm_api NOLOGIN NOINHERIT;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = 'c2gm_worker') THEN
    CREATE ROLE c2gm_worker NOLOGIN NOINHERIT;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = 'c2gm_maintenance') THEN
    CREATE ROLE c2gm_maintenance NOLOGIN NOINHERIT;
  END IF;
END $$;

REVOKE ALL ON SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL TABLES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL SEQUENCES IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA c2gm FROM PUBLIC;
REVOKE ALL ON ALL ROUTINES IN SCHEMA c2gm FROM PUBLIC;

GRANT USAGE ON SCHEMA c2gm TO c2gm_fn_owner, c2gm_api, c2gm_worker, c2gm_maintenance;

-- Sequence grants: audits_sequence_seq is restricted to c2gm_fn_owner so audit
-- sequence numbers are assigned only inside hardened audit functions.
DO $$
DECLARE
  seq_rec record;
BEGIN
  FOR seq_rec IN
    SELECT c.relname
    FROM pg_catalog.pg_class c
    JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = 'c2gm' AND c.relkind = 'S'
  LOOP
    EXECUTE format('GRANT USAGE ON SEQUENCE c2gm.%I TO c2gm_fn_owner', seq_rec.relname);
    IF seq_rec.relname <> 'audits_sequence_seq' THEN
      EXECUTE format(
        'GRANT USAGE ON SEQUENCE c2gm.%I TO c2gm_api, c2gm_worker, c2gm_maintenance',
        seq_rec.relname
      );
    END IF;
  END LOOP;
END $$;

-- Minimal privileges needed by SECURITY DEFINER mutation functions and triggers
-- owned by c2gm_fn_owner (never pg_database_owner, never DELETE on immutable evidence).
GRANT SELECT ON
  c2gm.principals,
  c2gm.accounts,
  c2gm.account_principals,
  c2gm.credentials,
  c2gm.auth_subjects,
  c2gm.sessions,
  c2gm.guest_handoffs,
  c2gm.erasure_tombstones,
  c2gm.positions,
  c2gm.items,
  c2gm.exercise_versions,
  c2gm.training_blocks,
  c2gm.runs,
  c2gm.drafts,
  c2gm.submissions,
  c2gm.submission_legality,
  c2gm.audit_jobs,
  c2gm.work_units,
  c2gm.audits,
  c2gm.audit_baselines,
  c2gm.help_commands,
  c2gm.help_acknowledgements,
  c2gm.challenges,
  c2gm.challenge_attempts,
  c2gm.challenge_verifications,
  c2gm.resolutions,
  c2gm.checkpoint_inputs,
  c2gm.checkpoint_assessments,
  c2gm.review_events,
  c2gm.command_receipts,
  c2gm.evaluator_manifests,
  c2gm.settings_versions,
  c2gm.rate_limit_buckets,
  c2gm.outcome_records,
  c2gm.exposures,
  c2gm.benchmark_sessions,
  c2gm.lesson_positions
TO c2gm_fn_owner;

GRANT INSERT ON
  c2gm.audits,
  c2gm.audit_baselines,
  c2gm.audit_jobs,
  c2gm.work_units,
  c2gm.accounts,
  c2gm.account_principals,
  c2gm.credentials,
  c2gm.auth_subjects,
  c2gm.sessions,
  c2gm.guest_handoffs,
  c2gm.rate_limit_buckets
TO c2gm_fn_owner;

-- UPDATE on submissions, audits, challenges, runs covers row locking (SELECT ... FOR UPDATE)
-- inside guard triggers; immutable_evidence() still blocks any actual UPDATE/DELETE on evidence.
GRANT UPDATE ON
  c2gm.audit_jobs,
  c2gm.work_units,
  c2gm.runs,
  c2gm.items,
  c2gm.training_blocks,
  c2gm.principals,
  c2gm.accounts,
  c2gm.account_principals,
  c2gm.credentials,
  c2gm.auth_subjects,
  c2gm.sessions,
  c2gm.guest_handoffs,
  c2gm.submissions,
  c2gm.audits,
  c2gm.challenges,
  c2gm.rate_limit_buckets
TO c2gm_fn_owner;

GRANT DELETE ON c2gm.rate_limit_buckets TO c2gm_fn_owner;

-- Explicit per-table grants for c2gm_api (ZERO DELETE and ZERO UPDATE on immutable evidence).
GRANT SELECT ON
  c2gm.erasure_tombstones,
  c2gm.erasure_ledger,
  c2gm.audits,
  c2gm.audit_baselines,
  c2gm.source_games,
  c2gm.source_game_revisions,
  c2gm.position_sources,
  c2gm.settings_versions,
  c2gm.benchmark_forms,
  c2gm.benchmark_form_items,
  c2gm.lessons,
  c2gm.lesson_versions,
  c2gm.lesson_positions,
  c2gm.import_watermarks,
  c2gm.objective_cache,
  c2gm.provider_cooldowns,
  c2gm.rate_limit_buckets,
  c2gm.billing_plans,
  c2gm.game_move_evals,
  c2gm.game_measures
TO c2gm_api;

GRANT SELECT, INSERT ON
  c2gm.evaluator_manifests,
  c2gm.positions,
  c2gm.exercise_versions,
  c2gm.key_verifications,
  c2gm.submissions,
  c2gm.submission_legality,
  c2gm.audit_jobs,
  c2gm.work_units,
  c2gm.help_commands,
  c2gm.help_acknowledgements,
  c2gm.challenges,
  c2gm.challenge_attempts,
  c2gm.challenge_verifications,
  c2gm.resolutions,
  c2gm.checkpoint_inputs,
  c2gm.checkpoint_assessments,
  c2gm.review_events,
  c2gm.command_receipts,
  c2gm.exposures,
  c2gm.outcome_records,
  c2gm.activity_events,
  c2gm.sync_acknowledgements,
  c2gm.benchmark_close_requests,
  c2gm.benchmark_results,
  c2gm.session_plans,
  c2gm.playout_moves,
  c2gm.recall_soundness
TO c2gm_api;

GRANT SELECT, INSERT, UPDATE ON
  c2gm.principals,
  c2gm.accounts,
  c2gm.credentials,
  c2gm.auth_subjects,
  c2gm.account_principals,
  c2gm.sessions,
  c2gm.guest_handoffs,
  c2gm.export_jobs,
  c2gm.erasure_jobs,
  c2gm.items,
  c2gm.training_blocks,
  c2gm.runs,
  c2gm.drafts,
  c2gm.import_jobs,
  c2gm.engine_budget,
  c2gm.billing_webhook_events,
  c2gm.billing_customers,
  c2gm.billing_checkouts,
  c2gm.polar_subscriptions,
  c2gm.billing_orders,
  c2gm.billing_refunds,
  c2gm.access_grants,
  c2gm.account_entitlements,
  c2gm.game_analysis_jobs,
  c2gm.game_baselines,
  c2gm.progression_run_state,
  c2gm.evidence_projection,
  c2gm.resolution_metrics,
  c2gm.fault_family_metrics,
  c2gm.item_statistics,
  c2gm.goals,
  c2gm.weekly_targets,
  c2gm.kept_positions,
  c2gm.benchmark_sessions,
  c2gm.practice_sessions,
  c2gm.playout_attempts,
  c2gm.repertoire_moves
TO c2gm_api;

GRANT SELECT, INSERT, UPDATE, DELETE ON
  c2gm.sign_in_challenges,
  c2gm.email_magic_tokens,
  c2gm.sign_in_throttle,
  c2gm.review_schedule
TO c2gm_api;

-- Explicit per-table grants for c2gm_worker (ZERO DELETE on any table, ZERO UPDATE on evidence).
GRANT SELECT ON
  c2gm.principals,
  c2gm.accounts,
  c2gm.account_principals,
  c2gm.access_grants,
  c2gm.account_entitlements,
  c2gm.billing_plans,
  c2gm.polar_subscriptions,
  c2gm.erasure_tombstones,
  c2gm.evaluator_manifests,
  c2gm.settings_versions,
  c2gm.training_blocks,
  c2gm.drafts,
  c2gm.submissions,
  c2gm.submission_legality,
  c2gm.audit_jobs,
  c2gm.audits,
  c2gm.audit_baselines,
  c2gm.challenges,
  c2gm.exposures,
  c2gm.game_baselines,
  c2gm.benchmark_sessions,
  c2gm.repertoire_moves,
  c2gm.kept_positions,
  c2gm.lessons,
  c2gm.lesson_versions,
  c2gm.lesson_positions,
  c2gm.goals,
  c2gm.weekly_targets,
  c2gm.session_plans
TO c2gm_worker;

GRANT SELECT, INSERT ON
  c2gm.work_units,
  c2gm.source_games,
  c2gm.source_game_revisions,
  c2gm.position_sources,
  c2gm.positions,
  c2gm.exercise_versions,
  c2gm.key_verifications,
  c2gm.resolutions,
  c2gm.review_events,
  c2gm.outcome_records,
  c2gm.activity_events,
  c2gm.challenge_verifications,
  c2gm.recall_soundness,
  c2gm.benchmark_results,
  c2gm.game_move_evals
TO c2gm_worker;

GRANT SELECT, INSERT, UPDATE ON
  c2gm.items,
  c2gm.game_analysis_jobs,
  c2gm.game_measures,
  c2gm.objective_cache,
  c2gm.provider_cooldowns,
  c2gm.import_jobs,
  c2gm.import_watermarks,
  c2gm.engine_budget,
  c2gm.runs,
  c2gm.progression_run_state,
  c2gm.evidence_projection,
  c2gm.resolution_metrics,
  c2gm.fault_family_metrics,
  c2gm.review_schedule,
  c2gm.item_statistics
TO c2gm_worker;

-- Explicit per-table grants for c2gm_maintenance (no GRANT ALL, no CREATE in c2gm).
GRANT SELECT ON
  c2gm.evaluator_manifests,
  c2gm.settings_versions,
  c2gm.billing_plans,
  c2gm.billing_webhook_events,
  c2gm.benchmark_forms,
  c2gm.benchmark_form_items,
  c2gm.lessons,
  c2gm.lesson_versions,
  c2gm.lesson_positions
TO c2gm_maintenance;

GRANT SELECT, INSERT, UPDATE, DELETE ON
  c2gm.principals,
  c2gm.accounts,
  c2gm.credentials,
  c2gm.auth_subjects,
  c2gm.account_principals,
  c2gm.sessions,
  c2gm.guest_handoffs,
  c2gm.sign_in_challenges,
  c2gm.email_magic_tokens,
  c2gm.sign_in_throttle,
  c2gm.export_jobs,
  c2gm.erasure_jobs,
  c2gm.erasure_ledger,
  c2gm.erasure_tombstones,
  c2gm.billing_customers,
  c2gm.billing_checkouts,
  c2gm.polar_subscriptions,
  c2gm.billing_orders,
  c2gm.billing_refunds,
  c2gm.access_grants,
  c2gm.account_entitlements,
  c2gm.runs,
  c2gm.drafts,
  c2gm.training_blocks,
  c2gm.benchmark_sessions,
  c2gm.benchmark_close_requests,
  c2gm.benchmark_results,
  c2gm.session_plans,
  c2gm.practice_sessions,
  c2gm.playout_attempts,
  c2gm.playout_moves,
  c2gm.import_jobs,
  c2gm.import_watermarks,
  c2gm.provider_cooldowns,
  c2gm.game_analysis_jobs,
  c2gm.game_move_evals,
  c2gm.game_measures,
  c2gm.game_baselines,
  c2gm.progression_run_state,
  c2gm.evidence_projection,
  c2gm.resolution_metrics,
  c2gm.fault_family_metrics,
  c2gm.review_schedule,
  c2gm.item_statistics,
  c2gm.goals,
  c2gm.weekly_targets,
  c2gm.kept_positions,
  c2gm.repertoire_moves,
  c2gm.recall_soundness,
  c2gm.rate_limit_buckets,
  c2gm.engine_budget,
  c2gm.objective_cache,
  c2gm.submissions,
  c2gm.submission_legality,
  c2gm.audit_jobs,
  c2gm.work_units,
  c2gm.audits,
  c2gm.audit_baselines,
  c2gm.help_commands,
  c2gm.help_acknowledgements,
  c2gm.challenges,
  c2gm.challenge_attempts,
  c2gm.challenge_verifications,
  c2gm.resolutions,
  c2gm.checkpoint_inputs,
  c2gm.checkpoint_assessments,
  c2gm.review_events,
  c2gm.command_receipts,
  c2gm.exposures,
  c2gm.outcome_records,
  c2gm.activity_events,
  c2gm.source_games,
  c2gm.source_game_revisions,
  c2gm.position_sources,
  c2gm.sync_acknowledgements,
  c2gm.positions,
  c2gm.items,
  c2gm.exercise_versions,
  c2gm.key_verifications
TO c2gm_maintenance;

-- Read-only views
GRANT SELECT ON
  c2gm.job_progress,
  c2gm.staged_review_evidence,
  c2gm.current_exercise_versions,
  c2gm.published_outcomes
TO c2gm_fn_owner, c2gm_api, c2gm_worker, c2gm_maintenance;

-- Pin search_path on every routine in schema c2gm, assign SECURITY DEFINER ownership
-- on workflow mutation routines (and guard triggers that lock protected rows FOR UPDATE),
-- keep immutable_evidence() SECURITY INVOKER, and grant EXECUTE only to exact callers.
DO $$
DECLARE
  fn record;
  kind_word text;
  sig text;
  is_trigger boolean;
BEGIN
  FOR fn IN
    SELECT
      p.oid,
      p.proname,
      p.prokind,
      p.prorettype,
      p.provolatile,
      pg_catalog.pg_get_function_identity_arguments(p.oid) AS identity_args
    FROM pg_catalog.pg_proc p
    JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
    WHERE n.nspname = 'c2gm' AND p.prokind IN ('f', 'p')
    ORDER BY p.proname, p.oid
  LOOP
    kind_word := CASE fn.prokind WHEN 'p' THEN 'PROCEDURE' ELSE 'FUNCTION' END;
    sig := format('c2gm.%I(%s)', fn.proname, fn.identity_args);
    is_trigger := (fn.prorettype = 'pg_catalog.trigger'::regtype);

    EXECUTE format('ALTER %s %s SET search_path = pg_catalog, c2gm, pg_temp', kind_word, sig);

    IF is_trigger THEN
      -- Keep immutable_evidence SECURITY INVOKER so pg_database_owner checks the actual caller.
      IF fn.proname <> 'immutable_evidence' THEN
        EXECUTE format('ALTER %s %s OWNER TO c2gm_fn_owner', kind_word, sig);
        EXECUTE format('ALTER %s %s SECURITY DEFINER', kind_word, sig);
      END IF;
    ELSIF fn.proname IN (
      'claim_job',
      'heartbeat_job',
      'defer_job_for_budget',
      'record_work',
      'seal_plan',
      'finish_audit',
      'end_exhausted_job',
      'cancel_inactive_jobs'
    ) THEN
      EXECUTE format('ALTER %s %s OWNER TO c2gm_fn_owner', kind_word, sig);
      EXECUTE format('ALTER %s %s SECURITY DEFINER', kind_word, sig);
      EXECUTE format('GRANT EXECUTE ON %s %s TO c2gm_worker, c2gm_fn_owner', kind_word, sig);
    ELSIF fn.proname IN (
      'complete_inline_audit',
      'promote_guest',
      'claim_guest',
      'consume_rate_limit'
    ) THEN
      EXECUTE format('ALTER %s %s OWNER TO c2gm_fn_owner', kind_word, sig);
      EXECUTE format('ALTER %s %s SECURITY DEFINER', kind_word, sig);
      EXECUTE format('GRANT EXECUTE ON %s %s TO c2gm_api, c2gm_fn_owner', kind_word, sig);
    ELSIF fn.proname = 'cancel_job' THEN
      EXECUTE format('ALTER %s %s OWNER TO c2gm_fn_owner', kind_word, sig);
      EXECUTE format('ALTER %s %s SECURITY DEFINER', kind_word, sig);
      EXECUTE format('GRANT EXECUTE ON %s %s TO c2gm_api, c2gm_maintenance, c2gm_fn_owner', kind_word, sig);
    ELSIF fn.proname IN ('principal_scope', 'valid_identity_array') OR fn.provolatile IN ('i', 's') THEN
      EXECUTE format(
        'GRANT EXECUTE ON %s %s TO c2gm_api, c2gm_worker, c2gm_maintenance, c2gm_fn_owner',
        kind_word,
        sig
      );
    END IF;
  END LOOP;
END $$;
