use super::*;

struct RunIndex<'a> {
    submissions: HashMap<&'a str, &'a SubmissionV2>,
    audits: HashMap<&'a str, &'a AuditV2>,
    canonical: HashMap<&'a str, Vec<&'a AuditV2>>,
    pinpoints: HashMap<&'a str, SafeInt>,
}

impl<'a> RunIndex<'a> {
    fn new(run: &'a RunEvidenceV2) -> Self {
        let submissions: HashMap<_, _> = run
            .submissions
            .iter()
            .map(|s| (s.submission_id.as_str(), s))
            .collect();
        let audits = run
            .audits
            .iter()
            .map(|a| (a.audit_id.as_str(), a))
            .collect();
        let mut canonical: HashMap<&str, Vec<&AuditV2>> = HashMap::new();
        for audit in &run.audits {
            let submission_id = audit.submission_id.as_str();
            if audit.is_operational_baseline()
                && submissions.get(submission_id).is_some_and(|submission| {
                    submission.evaluator_manifest_sha256 == audit.evaluator_manifest_sha256
                })
            {
                canonical.entry(submission_id).or_default().push(audit);
            }
        }
        for audits in canonical.values_mut() {
            audits.sort_unstable_by_key(|audit| audit.sequence);
        }
        let mut pinpoints: HashMap<&str, SafeInt> = HashMap::new();
        for hint in &run.assistance {
            if hint.tier == AssistanceTier::Pinpoint
                && let Some(submission) = hint.submission_id.as_deref()
            {
                pinpoints
                    .entry(submission)
                    .and_modify(|at| *at = (*at).min(hint.authorized_at_ms))
                    .or_insert(hint.authorized_at_ms);
            }
        }
        Self {
            submissions,
            audits,
            canonical,
            pinpoints,
        }
    }

    fn canonical_for(&self, submission: &SubmissionV2, at: SafeInt) -> Option<&'a AuditV2> {
        self.canonical
            .get(submission.submission_id.as_str())?
            .iter()
            .copied()
            .find(|audit| audit.created_at_ms <= at)
    }

    fn pinpoint_at(&self, submission_id: &str, at: SafeInt) -> bool {
        self.pinpoints
            .get(submission_id)
            .is_some_and(|&first| first <= at)
    }
}

impl RunEvidenceV2 {
    pub fn validate(&self) -> Validation {
        if !id(&self.run_id)
            || !id(&self.position_id)
            || self.submissions.len() > 1024
            || self.audits.len() > 4096
            || self.assistance.len() > 4096
            || self.challenges.len() > 1024
            || (self.mode == EvidenceMode::StrictOtb
                && self.drill == EvidenceDrill::AssistedEvalBar)
        {
            return Err("INVALID_RUN_EVIDENCE");
        }
        if !unique(self.submissions.iter().map(|s| &s.submission_id))
            || !unique(self.submissions.iter().map(|s| &s.idempotency_key))
            || !unique(self.audits.iter().map(|a| &a.audit_id))
            || !unique(self.audits.iter().map(|a| a.sequence))
            || !unique(self.assistance.iter().map(|h| &h.event_id))
            || !unique(self.challenges.iter().map(|ch| &ch.challenge_id))
            || !unique(
                self.challenges
                    .iter()
                    .flat_map(|ch| ch.attempts.iter().map(|attempt| &attempt.attempt_id)),
            )
            || !unique(self.challenges.iter().flat_map(|ch| {
                ch.verifications
                    .iter()
                    .map(|verify| &verify.verification_id)
            }))
        {
            return Err("DUPLICATE_EVIDENCE_ID");
        }
        self.validate_submissions()?;
        let index = RunIndex::new(self);
        for audit in &self.audits {
            self.validate_audit(audit, &index)?;
        }
        for hint in &self.assistance {
            self.validate_assistance(hint, &index)?;
        }
        for challenge in &self.challenges {
            self.validate_challenge(challenge, &index)?;
        }
        if self
            .assistance
            .iter()
            .any(|hint| hint.tier == AssistanceTier::Solution)
            && self
                .resolution
                .as_ref()
                .is_none_or(|r| r.outcome != ResolutionOutcome::GivenUp)
        {
            return Err("SOLUTION_WITHOUT_GIVE_UP");
        }
        if let Some(resolution) = &self.resolution {
            self.validate_resolution(resolution, &index)?;
        }
        Ok(())
    }

    fn validate_submissions(&self) -> Validation {
        let Some(first) = self.submissions.first() else {
            return Ok(());
        };
        let history = &first.tree.history;
        let mut previous: Option<&SubmissionV2> = None;
        for (offset, submission) in self.submissions.iter().enumerate() {
            submission.validate()?;
            if submission.run_id != self.run_id
                || submission.mode != self.mode
                || submission.tree.position_id != self.position_id
                || submission.tree.drill != self.drill.as_str()
                || submission.attempt_index.get() != offset as u64 + 1
                || submission.initial_submission_id != first.submission_id
                || submission.previous_submission_id.as_ref() != previous.map(|s| &s.submission_id)
                || previous.is_some_and(|s| submission.submitted_at_ms < s.submitted_at_ms)
                || submission.evaluator_manifest_sha256 != first.evaluator_manifest_sha256
                || submission.tree.root_fen != first.tree.root_fen
                || submission.tree.history.start_fen != history.start_fen
                || submission.tree.history.moves != history.moves
                || submission.tree.history.completeness != history.completeness
            {
                return Err("INVALID_RUN_SUBMISSION_CHAIN");
            }
            previous = Some(submission);
        }
        Ok(())
    }

    fn validate_audit(&self, audit: &AuditV2, index: &RunIndex<'_>) -> Validation {
        audit.validate()?;
        let submission = index
            .submissions
            .get(audit.submission_id.as_str())
            .ok_or("INVALID_AUDIT_SOURCE")?;
        if submission.mode != audit.mode
            || submission.snapshot_sha256 != audit.input_sha256
            || (audit.audit_purpose != AuditPurpose::Reprocess
                && submission.evaluator_manifest_sha256 != audit.evaluator_manifest_sha256)
            || audit.created_at_ms < submission.submitted_at_ms
            || audit
                .faults
                .iter()
                .any(|fault| !submission.tree.nodes.contains_key(&fault.node_id))
        {
            return Err("INVALID_AUDIT_SOURCE");
        }
        match audit.supersedes_audit_id.as_deref() {
            Some(old)
                if index.audits.get(old).is_none_or(|old| {
                    old.submission_id != audit.submission_id
                        || old.sequence >= audit.sequence
                        || old.created_at_ms > audit.created_at_ms
                }) =>
            {
                Err("INVALID_AUDIT_LINEAGE")
            }
            None if audit.audit_purpose == AuditPurpose::Reprocess => Err("MISSING_AUDIT_LINEAGE"),
            _ => Ok(()),
        }
    }

    fn current_at(&self, at: SafeInt) -> Option<&SubmissionV2> {
        let end = self
            .submissions
            .partition_point(|s| s.submitted_at_ms <= at);
        end.checked_sub(1).map(|i| &self.submissions[i])
    }

    fn validate_assistance(&self, hint: &AssistanceV2, index: &RunIndex<'_>) -> Validation {
        hint.validate()?;
        if hint.run_id != self.run_id
            || hint.mode != self.mode
            || hint
                .submission_id
                .as_deref()
                .is_some_and(|submission| !index.submissions.contains_key(submission))
            || (hint.tier == AssistanceTier::EvalBar
                && self.drill != EvidenceDrill::AssistedEvalBar)
        {
            return Err("INVALID_ASSISTANCE_SOURCE");
        }
        if matches!(
            hint.tier,
            AssistanceTier::Pinpoint | AssistanceTier::GeometricHint
        ) {
            let submission = self
                .current_at(hint.authorized_at_ms)
                .ok_or("MISSING_ASSISTANCE_SUBMISSION")?;
            if hint.submission_id.as_ref() != Some(&submission.submission_id)
                || index
                    .canonical_for(submission, hint.authorized_at_ms)
                    .is_none_or(|audit| audit.faults.is_empty())
            {
                return Err("INVALID_CLUE_BASELINE");
            }
            if hint.tier == AssistanceTier::GeometricHint
                && !index.pinpoint_at(&submission.submission_id, hint.authorized_at_ms)
            {
                return Err("MISSING_PINPOINT");
            }
        }
        Ok(())
    }

    fn validate_challenge(&self, challenge: &ChallengeV2, index: &RunIndex<'_>) -> Validation {
        challenge.validate()?;
        let audit = *index
            .audits
            .get(challenge.source_audit_id.as_str())
            .ok_or("INVALID_CHALLENGE_SOURCE")?;
        let submission = index
            .submissions
            .get(audit.submission_id.as_str())
            .ok_or("INVALID_CHALLENGE_SOURCE")?;
        let fault_ids: HashSet<_> = audit.faults.iter().map(|fault| &fault.fault_id).collect();
        let challenge_fault_ids: HashSet<_> = challenge.fault_ids.iter().collect();
        if challenge.run_id != self.run_id
            || !audit.is_operational_baseline()
            || index
                .canonical_for(submission, SafeInt(MAX_SAFE_INTEGER))
                .is_none_or(|source| source.audit_id != audit.audit_id)
            || !challenge_fault_ids.is_subset(&fault_ids)
            || challenge.verifications.iter().any(|verify| {
                verify.evaluator_manifest_sha256 != audit.evaluator_manifest_sha256
                    || verify
                        .remaining_fault_ids
                        .iter()
                        .any(|fault| !challenge_fault_ids.contains(fault))
            })
        {
            return Err("INVALID_CHALLENGE_SOURCE");
        }
        for attempt in &challenge.attempts {
            if attempt.entered_at_ms < audit.created_at_ms
                || self
                    .current_at(attempt.entered_at_ms)
                    .is_none_or(|current| current.submission_id != submission.submission_id)
                || !index.pinpoint_at(&submission.submission_id, attempt.entered_at_ms)
                || self
                    .resolution
                    .as_ref()
                    .is_some_and(|res| attempt.entered_at_ms > res.resolved_at_ms)
            {
                return Err("INVALID_CHALLENGE_ENTRY");
            }
        }
        Ok(())
    }

    fn validate_resolution(&self, resolution: &ResolutionV2, index: &RunIndex<'_>) -> Validation {
        resolution.validate()?;
        let at = resolution.resolved_at_ms;
        let first = self.submissions.first();
        let latest = self.submissions.last();
        let baseline = first.and_then(|s| index.canonical_for(s, at));
        let current = latest.and_then(|s| index.canonical_for(s, at));
        if resolution.run_id != self.run_id
            || resolution.mode != self.mode
            || resolution.initial_submission_id.as_ref() != first.map(|s| &s.submission_id)
            || resolution.final_submission_id.as_ref() != latest.map(|s| &s.submission_id)
            || resolution.initial_audit_id.as_ref() != baseline.map(|audit| &audit.audit_id)
            || latest.is_some_and(|submission| submission.submitted_at_ms > at)
        {
            return Err("INVALID_RESOLUTION_BASELINE");
        }
        let assistance_ids: HashSet<_> = resolution.assistance_event_ids.iter().collect();
        if assistance_ids.len() != self.assistance.len()
            || self
                .assistance
                .iter()
                .any(|h| h.authorized_at_ms > at || !assistance_ids.contains(&h.event_id))
        {
            return Err("INVALID_RESOLUTION_ASSISTANCE");
        }
        match resolution.outcome {
            ResolutionOutcome::GivenUp | ResolutionOutcome::Abandoned => return Ok(()),
            ResolutionOutcome::ClosedNotAssessed => {
                if matches!(
                    resolution.verification,
                    ResolutionVerificationV2::ReviewPolicy { audit_id: None }
                ) && current.is_none()
                    && baseline.is_none()
                {
                    return Ok(());
                }
                return Err("INVALID_CLOSED_RESOLUTION");
            }
            ResolutionOutcome::ClosedWithoutCorrection => {
                let Some(current) = current else {
                    return Err("MISSING_CURRENT_BASELINE");
                };
                if matches!(
                    &resolution.verification,
                    ResolutionVerificationV2::ReviewPolicy { audit_id: Some(id) }
                        if id == &current.audit_id && !current.faults.is_empty()
                ) {
                    return Ok(());
                }
                return Err("INVALID_CLOSED_RESOLUTION");
            }
            _ => {}
        }
        let baseline = baseline.ok_or("MISSING_ORIGINAL_BASELINE")?;
        let current = current.ok_or("MISSING_CURRENT_BASELINE")?;
        if resolution.outcome.initial() != baseline.faults.is_empty() {
            return Err("INVALID_ORIGINAL_OUTCOME");
        }
        match &resolution.verification {
            ResolutionVerificationV2::Submission {
                submission_id,
                audit_id,
            } => {
                if &current.audit_id != audit_id
                    || &current.submission_id != submission_id
                    || !current.faults.is_empty()
                {
                    return Err("INVALID_SUBMISSION_REPAIR");
                }
                Ok(())
            }
            ResolutionVerificationV2::Challenges { challenge_ids } => {
                self.validate_challenge_repair(challenge_ids, current, at)
            }
            ResolutionVerificationV2::GiveUp {}
            | ResolutionVerificationV2::ReviewPolicy { .. }
            | ResolutionVerificationV2::Expiry {} => Err("INVALID_SUCCESS_VERIFICATION"),
        }
    }

    fn validate_challenge_repair(
        &self,
        challenge_ids: &[String],
        current: &AuditV2,
        at: SafeInt,
    ) -> Validation {
        if current.faults.is_empty() {
            return Err("MISSING_CHALLENGE_FAULT");
        }
        let mut repaired = HashSet::new();
        for id in challenge_ids {
            let challenge = self
                .challenges
                .iter()
                .find(|challenge| &challenge.challenge_id == id)
                .filter(|challenge| {
                    challenge.source_audit_id == current.audit_id && challenge.repaired_at(at)
                })
                .ok_or("INCOMPLETE_CHALLENGE_REPAIR")?;
            repaired.extend(&challenge.fault_ids);
        }
        if current
            .faults
            .iter()
            .any(|fault| !repaired.contains(&fault.fault_id))
        {
            return Err("UNCOVERED_CHALLENGE_FAULT");
        }
        Ok(())
    }
}
