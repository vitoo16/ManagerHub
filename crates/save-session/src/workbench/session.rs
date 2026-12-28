//! SelectionSession persistence and archive merge methods for browser workbenches.
use super::*;

impl SelectionSession {
    fn workbench_binding(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
    ) -> Result<Binding, SessionError> {
        let active = self.active(id)?;
        let club = active
            .selection
            .context
            .managed_club
            .as_ref()
            .ok_or(SessionError::InvalidQuery)?
            .uid;
        active.validate_club_plan(club, &request.plan)?;
        let (_, _, mut solutions) =
            active.evaluate_plans(Some(club), std::slice::from_ref(&request.plan), &[])?;
        let solution = solutions
            .pop()
            .filter(|s| s.complete && s.lineup.len() == 11)
            .ok_or(SessionError::InvalidQuery)?;
        let starters: BTreeSet<_> = solution
            .lineup
            .iter()
            .map(|r| r.player_id.clone())
            .collect();
        if starters.len() != 11 {
            return Err(SessionError::InvalidQuery);
        }
        let mut leaders = BTreeSet::new();
        for player in &starters {
            let uid = active
                .club_player_uid(club, player)
                .ok_or(SessionError::InvalidQuery)?;
            let football = active.football(uid).ok_or(SessionError::InvalidQuery)?;
            if ["leadership", "teamwork"].iter().all(|key| {
                football
                    .attribute(key)
                    .is_some_and(|v| (1..=20).contains(&v))
            }) {
                leaders.insert(player.clone());
            }
        }
        let scope = digest(&json_bytes(&(
            "managerhub.native-workbench.scope.v1",
            &active.selection.source.sha256,
            club,
            request.active,
        ))?);
        let mut plan = request.plan.clone();
        plan.excluded_player_ids.sort();
        let lineup: BTreeMap<_, _> = solution
            .lineup
            .iter()
            .map(|r| (r.slot.id.clone(), r.player_id.clone()))
            .collect();
        if lineup.len() != 11 {
            return Err(SessionError::InvalidQuery);
        }
        let mut hash = Sha256::new();
        hash.update(json_bytes(&(
            "managerhub.native-workbench.revision.v1",
            &scope,
            plan,
            &lineup,
        ))?);
        if active.selection.context.mode == ReadMode::Editor {
            for change in active.drafts.current_changes() {
                let key = change.key;
                if key.kind == DraftEntity::Player
                    && (key.field.starts_with("attributes.")
                        || key.field.starts_with("positions.")
                        || matches!(key.field, "weeklyWageGbp" | "contractExpiresAt"))
                    && active
                        .index
                        .public_football(key.uid)
                        .is_some_and(|p| p.identity.club_uid == Some(club))
                {
                    hash.update(json_bytes(change)?);
                    hash.update(b"\n");
                }
            }
        }
        let revision = format!("{:x}", hash.finalize());
        let path = root.join(format!("workbench-{}-{}.json", scope, request.kind.name()));
        Ok(Binding {
            scope,
            revision,
            starters,
            lineup,
            leaders,
            club,
            path,
        })
    }
    fn validate_workbench(
        &self,
        id: &str,
        kind: WorkbenchKind,
        binding: &Binding,
        library: &Library,
    ) -> Result<(), SessionError> {
        if library.schema != SCHEMA
            || library.scope != binding.scope
            || library.kind != kind
            || library.records.len() > MAX_WORKBENCH_RECORDS
        {
            return Err(SessionError::InvalidQuery);
        }
        let active = self.active(id)?;
        let mut ids = BTreeSet::new();
        for r in &library.records {
            let current = r.revision == binding.revision;
            if !record_id(&r.id)
                || !ids.insert(&r.id)
                || !timestamp(&r.saved_at)
                || !hex_digest(&r.revision)
            {
                return Err(SessionError::InvalidQuery);
            }
            let member = |id: &str| active.club_player_uid(binding.club, id).is_some();
            let valid = match kind {
                WorkbenchKind::Contingency => {
                    exact::<Contingency>(&r.value, &["absentIds", "strategy"]).is_some_and(|p| {
                        p.absent_ids.len() <= MAX_ABSENCES
                            && p.absent_ids.iter().collect::<BTreeSet<_>>().len()
                                == p.absent_ids.len()
                            && p.absent_ids
                                .iter()
                                .all(|id| member(id) && (!current || binding.starters.contains(id)))
                    })
                }
                WorkbenchKind::Leadership => {
                    exact::<Leadership>(&r.value, &["captainId", "viceId"]).is_some_and(|p| {
                        (p.vice_id.is_empty() || p.vice_id != p.captain_id)
                            && [&p.captain_id, &p.vice_id].iter().all(|id| {
                                id.is_empty()
                                    || (member(id) && (!current || binding.leaders.contains(*id)))
                            })
                    })
                }
                WorkbenchKind::Training => r.value.as_u64().is_some_and(|n| (1..=20).contains(&n)),
                WorkbenchKind::Continuity => exact::<ContinuityCriteria>(
                    &r.value,
                    &[
                        "years",
                        "maxAge",
                        "maximumWeeklyWageGbp",
                        "minimumAverageFit",
                    ],
                )
                .is_some_and(ContinuityCriteria::valid),
                WorkbenchKind::Review => valid_review(&r.value),
                WorkbenchKind::Opposition => {
                    OpponentTrialAssumption::parse(&r.value).is_some_and(|p| {
                        p.opponent_uid != binding.club
                            && active
                                .index
                                .opponent_club(p.opponent_uid)
                                .is_some_and(|club| club.full_name == p.opponent_name)
                    })
                }
            };
            if !valid {
                return Err(SessionError::InvalidQuery);
            }
        }
        Ok(())
    }
    fn read_workbench_library(
        &self,
        id: &str,
        kind: WorkbenchKind,
        binding: &Binding,
        root: &Path,
    ) -> Result<(Library, Option<String>), SessionError> {
        let raw = read_record(root, &binding.path, MAX_BYTES)?;
        let library = match &raw {
            Some(raw) if raw.encode_utf16().count() <= MAX_CHARS => {
                serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?
            }
            Some(_) => return Err(SessionError::InvalidQuery),
            None => Library {
                schema: SCHEMA.to_owned(),
                scope: binding.scope.clone(),
                kind,
                records: Vec::new(),
            },
        };
        self.validate_workbench(id, kind, binding, &library)?;
        Ok((library, raw))
    }
    pub fn read_workbench(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
    ) -> Result<WorkbenchSnapshot, SessionError> {
        let binding = self.workbench_binding(id, request, root)?;
        let (_, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        Ok(snapshot(id, binding, raw))
    }
    fn legacy_binding(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        binding: &Binding,
    ) -> Result<Binding, SessionError> {
        if request.kind == WorkbenchKind::Opposition {
            return Err(SessionError::InvalidQuery);
        }
        let (scope, revision) =
            self.active(id)?
                .legacy_workbench_revision(binding.club, request, &binding.lineup)?;
        Ok(Binding {
            scope,
            revision,
            ..binding.clone()
        })
    }

    /// Validate the complete old catalogue, then copy only the exact current
    /// Browser revision into the independently derived native revision.
    fn rebind_legacy_records(
        &self,
        id: &str,
        kind: WorkbenchKind,
        binding: &Binding,
        legacy: &Binding,
        incoming: Library,
    ) -> Result<(Vec<Record>, usize), SessionError> {
        self.validate_workbench(id, kind, legacy, &incoming)?;
        let total = incoming.records.len();
        let records: Vec<_> = incoming
            .records
            .into_iter()
            .filter(|record| record.revision == legacy.revision)
            .map(|record| Record {
                revision: binding.revision.clone(),
                ..record
            })
            .collect();
        let skipped = total - records.len();
        Ok((records, skipped))
    }

    pub fn workbench_legacy_binding(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
    ) -> Result<WorkbenchLegacyBinding, SessionError> {
        if request.kind == WorkbenchKind::Opposition {
            return Err(SessionError::InvalidQuery);
        }
        let binding = self.workbench_binding(id, request, root)?;
        let legacy = self.legacy_binding(id, request, &binding)?;
        Ok(WorkbenchLegacyBinding {
            id: id.to_owned(),
            scope: binding.scope,
            revision: binding.revision,
            legacy_scope: legacy.scope,
            legacy_revision: legacy.revision,
        })
    }

    fn evaluate_saved_opposition(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        scenario: &OpponentTrialAssumption,
    ) -> Result<SessionMatchday, SessionError> {
        let report = self.matchday(id, scenario.request(request))?;
        if !matches!(report.data(), MatchdayData::OpponentTrial(result)
            if result.trial.is_some()
            && result.baseline.opposition.club.full_name == scenario.opponent_name
            && result.model == scenario.model)
        {
            return Err(SessionError::InvalidQuery);
        }
        Ok(report)
    }

    /// Restore by record identity from the exact reviewed library token and
    /// current plan revision, not a renderer-provided scenario or cached XI.
    pub fn restore_opponent_trial(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
        saved_id: &str,
    ) -> Result<SessionMatchday, SessionError> {
        let mut records = self.reviewed_opponent_trials(
            id,
            request,
            root,
            expected_revision,
            expected_token,
            &[saved_id.to_owned()],
        )?;
        let (_, _, scenario) = records.pop().ok_or(SessionError::InvalidQuery)?;
        self.evaluate_saved_opposition(id, request, &scenario)
    }

    fn reviewed_opponent_trials(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
        saved_ids: &[String],
    ) -> Result<Vec<(String, String, OpponentTrialAssumption)>, SessionError> {
        if request.kind != WorkbenchKind::Opposition
            || !(1..=MAX_COMPARED_OPPONENT_TRIALS).contains(&saved_ids.len())
            || saved_ids.iter().any(|id| !record_id(id))
            || saved_ids.iter().collect::<BTreeSet<_>>().len() != saved_ids.len()
        {
            return Err(SessionError::InvalidQuery);
        }
        let snapshot = self.read_workbench(id, request, root)?;
        if snapshot.revision() != expected_revision || snapshot.token() != Some(expected_token) {
            return Err(SessionError::StorageConflict);
        }
        let records = snapshot.records()?;
        saved_ids
            .iter()
            .map(|id| {
                let record = records
                    .iter()
                    .find(|r| r.id == *id && r.current)
                    .ok_or(SessionError::InvalidQuery)?;
                let WorkbenchValue::Opposition(scenario) = &record.value else {
                    return Err(SessionError::InvalidQuery);
                };
                Ok((record.id.clone(), record.saved_at.clone(), scenario.clone()))
            })
            .collect()
    }

    /// Compare two or three exact current records against a common hypothetical
    /// opponent XI and own baseline. Recompute them together, with no writes.
    pub fn compare_opponent_trials(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
        saved_ids: &[String],
    ) -> Result<SavedOpponentTrialComparison, SessionError> {
        if saved_ids.len() < 2 {
            return Err(SessionError::InvalidQuery);
        }
        let records = self.reviewed_opponent_trials(
            id,
            request,
            root,
            expected_revision,
            expected_token,
            saved_ids,
        )?;
        let first = &records[0].2;
        if records.iter().any(|(_, _, scenario)| {
            scenario.opponent_uid != first.opponent_uid
                || scenario.formation != first.formation
                || scenario.model != first.model
        }) {
            return Err(SessionError::InvalidQuery);
        }
        let active = self.active(id)?;
        let club = active
            .selection
            .context
            .managed_club
            .as_ref()
            .ok_or(SessionError::InvalidQuery)?
            .uid;
        let priorities: Vec<_> = records
            .iter()
            .map(|(_, _, scenario)| scenario.priority.clone())
            .collect();
        let (baseline, results) = active.evaluate_opponent_trials(
            club,
            first.opponent_uid,
            first.formation,
            &request.plan,
            request.active,
            &priorities,
        )?;
        if baseline.opposition.club.full_name != first.opponent_name
            || results.len() != records.len()
        {
            return Err(SessionError::InvalidQuery);
        }
        let trials = records
            .into_iter()
            .zip(results)
            .map(|((record_id, saved_at, scenario), evaluation)| {
                Ok(ComparedOpponentTrial {
                    record_id,
                    saved_at,
                    scenario,
                    evaluation: evaluation.ok_or(SessionError::InvalidQuery)?,
                })
            })
            .collect::<Result<_, SessionError>>()?;
        Ok(SavedOpponentTrialComparison {
            id: id.into(),
            baseline,
            trials,
        })
    }

    /// Export the exact native assumptions catalogue, including prior revisions,
    /// not calculated lineups or any source/save bytes.
    pub fn export_workbench_archive(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: &str,
    ) -> Result<(String, WorkbenchSnapshot), SessionError> {
        let snapshot = self.read_workbench(id, request, root)?;
        if snapshot.revision() != expected_revision || snapshot.token() != Some(expected_token) {
            return Err(SessionError::StorageConflict);
        }
        let raw = snapshot.raw.as_ref().ok_or(SessionError::InvalidQuery)?;
        let library: Library = serde_json::from_str(raw).map_err(|_| SessionError::InvalidQuery)?;
        if encode_library(&library)? != *raw {
            return Err(SessionError::InvalidQuery);
        }
        let archive = Archive {
            schema: ARCHIVE_SCHEMA.into(),
            storage: "native".into(),
            kind: request.kind,
            sha256: digest(&json_bytes(&(
                ARCHIVE_SCHEMA,
                "native",
                request.kind,
                &raw,
            ))?),
            raw: raw.clone(),
        };
        let encoded = serde_json::to_string(&archive).map_err(|_| SessionError::InvalidQuery)?;
        if encoded.len() > MAX_ARCHIVE_BYTES {
            return Err(SessionError::StorageLimit);
        }
        Ok((encoded, snapshot))
    }

    /// Preview an explicitly selected local file, bound to the displayed
    /// library and working plan. The candidate is frozen, never reread at
    /// confirmation. Current opposition additions must pass the canonical
    /// complete solve; older revisions remain historical assumptions only.
    pub fn review_workbench_archive(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: Option<&str>,
        path: &Path,
    ) -> Result<(ReviewedWorkbenchArchive, WorkbenchSnapshot), SessionError> {
        let binding = self.workbench_binding(id, request, root)?;
        let (mut local, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        let token = raw.as_ref().map(|s| digest(s.as_bytes()));
        if binding.revision != expected_revision || token.as_deref() != expected_token {
            return Err(SessionError::StorageConflict);
        }
        // A hand-edited or ambiguous local catalogue must not be silently
        // normalized as a side effect of importing new records.
        if let Some(raw) = &raw
            && encode_library(&local)? != *raw
        {
            return Err(SessionError::InvalidQuery);
        }
        let encoded = crate::read_bounded_json_path(path, MAX_ARCHIVE_BYTES)?;
        let archive = parse_archive(&encoded, request.kind)?;
        let (records, legacy) = match archive.storage.as_str() {
            "native" => {
                let incoming = decode_archive_payload(&archive, true)?;
                self.validate_workbench(id, request.kind, &binding, &incoming)?;
                (incoming.records, None)
            }
            "browser" => {
                let legacy = self.legacy_binding(id, request, &binding)?;
                // Browser JSON property order differs from the native writer.
                // Reject duplicate keys without requiring native byte ordering.
                let strict: crate::portable_json::StrictValue =
                    serde_json::from_str(&archive.raw).map_err(|_| SessionError::InvalidQuery)?;
                let incoming: Library =
                    serde_json::from_value(strict.0).map_err(|_| SessionError::InvalidQuery)?;
                let (records, skipped) =
                    self.rebind_legacy_records(id, request.kind, &binding, &legacy, incoming)?;
                (
                    records,
                    Some(LegacyArchiveReview {
                        scope: legacy.scope,
                        revision: legacy.revision,
                        skipped,
                    }),
                )
            }
            _ => return Err(SessionError::InvalidQuery),
        };
        let total = records.len();
        let before = local.records.len();
        let count = merge_records(&mut local, records)?;
        self.validate_workbench(id, request.kind, &binding, &local)?;
        let mut added = Vec::with_capacity(count);
        for record in &local.records[before..] {
            let current = record.revision == binding.revision;
            let value = WorkbenchValue::parse(request.kind, record.value.clone())?;
            if current && let WorkbenchValue::Opposition(scenario) = &value {
                self.evaluate_saved_opposition(id, request, scenario)?;
            }
            added.push(SavedWorkbenchRecord {
                id: record.id.clone(),
                saved_at: record.saved_at.clone(),
                current,
                value,
            });
        }
        let candidate = if count == 0 {
            None
        } else {
            Some(encode_library(&local)?)
        };
        let review = ReviewedWorkbenchArchive {
            id: id.into(),
            kind: request.kind,
            path: binding.path.clone(),
            scope: binding.scope.clone(),
            revision: binding.revision.clone(),
            token,
            candidate,
            added,
            duplicates: total - count,
            legacy,
        };
        Ok((review, snapshot(id, binding, raw)))
    }

    /// Consume the exact review under the existing catalogue lock. Never
    /// overwrite a competing update, import across A/B or rebind a revision.
    pub fn confirm_workbench_archive(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        review: ReviewedWorkbenchArchive,
    ) -> Result<WorkbenchSnapshot, SessionError> {
        if review.kind != request.kind || review.id != id {
            return Err(SessionError::InvalidQuery);
        }
        let binding = self.workbench_binding(id, request, root)?;
        if binding.scope != review.scope
            || binding.revision != review.revision
            || binding.path != review.path
        {
            return Err(SessionError::StorageConflict);
        }
        if let Some(legacy) = &review.legacy {
            let current = self.legacy_binding(id, request, &binding)?;
            if current.scope != legacy.scope || current.revision != legacy.revision {
                return Err(SessionError::StorageConflict);
            }
        }
        let _lock = lock_catalogue(root, "workbench.lock")?;
        let (_, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        if raw.as_ref().map(|s| digest(s.as_bytes())) != review.token {
            return Err(SessionError::StorageConflict);
        }
        if let Some(next) = review.candidate {
            persist_record(root, &binding.path, &next, false)?;
            Ok(snapshot(id, binding, Some(next)))
        } else {
            Ok(snapshot(id, binding, raw))
        }
    }

    pub fn change_workbench(
        &self,
        id: &str,
        request: &WorkbenchRequest,
        root: &Path,
        expected_revision: &str,
        expected_token: Option<&str>,
        change: WorkbenchChange,
    ) -> Result<WorkbenchSnapshot, SessionError> {
        let binding = self.workbench_binding(id, request, root)?;
        if binding.revision != expected_revision {
            return Err(SessionError::StorageConflict);
        }
        let _lock = lock_catalogue(root, "workbench.lock")?;
        let (mut library, raw) = self.read_workbench_library(id, request.kind, &binding, root)?;
        if raw.as_ref().map(|s| digest(s.as_bytes())).as_deref() != expected_token {
            return Err(SessionError::StorageConflict);
        }
        match change {
            WorkbenchChange::Save {
                record_id,
                saved_at,
                value,
            } => {
                if library.records.len() >= MAX_WORKBENCH_RECORDS {
                    return Err(SessionError::StorageLimit);
                }
                if request.kind == WorkbenchKind::Opposition {
                    let scenario =
                        OpponentTrialAssumption::parse(&value).ok_or(SessionError::InvalidQuery)?;
                    self.evaluate_saved_opposition(id, request, &scenario)?;
                }
                library.records.insert(
                    0,
                    Record {
                        id: record_id,
                        saved_at,
                        revision: binding.revision.clone(),
                        value,
                    },
                );
            }
            WorkbenchChange::Remove { record_id } => {
                let i = library
                    .records
                    .iter()
                    .position(|record| record.id == record_id)
                    .ok_or(SessionError::InvalidQuery)?;
                library.records.remove(i);
            }
            WorkbenchChange::Import { archive } => {
                if request.kind == WorkbenchKind::Opposition {
                    return Err(SessionError::InvalidQuery);
                }
                let incoming = decode_archive(&archive, "native", request.kind)?;
                self.validate_workbench(id, request.kind, &binding, &incoming)?;
                if merge_records(&mut library, incoming.records)? == 0 {
                    return Ok(snapshot(id, binding, raw));
                }
            }
            WorkbenchChange::ImportLegacy {
                archive,
                expected_legacy_revision,
            } => {
                if request.kind == WorkbenchKind::Opposition {
                    return Err(SessionError::InvalidQuery);
                }
                let legacy = self.legacy_binding(id, request, &binding)?;
                if legacy.revision != expected_legacy_revision {
                    return Err(SessionError::StorageConflict);
                }
                let incoming = decode_archive(&archive, "browser", request.kind)?;
                let (records, _) =
                    self.rebind_legacy_records(id, request.kind, &binding, &legacy, incoming)?;
                if merge_records(&mut library, records)? == 0 {
                    return Ok(snapshot(id, binding, raw));
                }
            }
        }
        self.validate_workbench(id, request.kind, &binding, &library)?;
        let next = encode_library(&library)?;
        persist_record(root, &binding.path, &next, false)?;
        Ok(snapshot(id, binding, Some(next)))
    }
}
fn encode_library(library: &Library) -> Result<String, SessionError> {
    let next = serde_json::to_string(library).map_err(|_| SessionError::InvalidQuery)?;
    if next.len() > MAX_BYTES || next.encode_utf16().count() > MAX_CHARS {
        return Err(SessionError::StorageLimit);
    }
    Ok(next)
}

fn parse_archive(encoded: &str, kind: WorkbenchKind) -> Result<Archive, SessionError> {
    if encoded.is_empty() || encoded.len() > MAX_ARCHIVE_BYTES {
        return Err(SessionError::StorageLimit);
    }
    let archive: Archive = serde_json::from_str(encoded).map_err(|_| SessionError::InvalidQuery)?;
    if archive.schema != ARCHIVE_SCHEMA
        || !matches!(archive.storage.as_str(), "native" | "browser")
        || archive.kind != kind
        || archive.raw.len() > MAX_BYTES
        || archive.raw.encode_utf16().count() > MAX_CHARS
        || archive.sha256
            != digest(&json_bytes(&(
                ARCHIVE_SCHEMA,
                &archive.storage,
                kind,
                &archive.raw,
            ))?)
    {
        return Err(SessionError::InvalidQuery);
    }
    Ok(archive)
}

fn decode_archive_payload(archive: &Archive, strict_native: bool) -> Result<Library, SessionError> {
    let library: Library =
        serde_json::from_str(&archive.raw).map_err(|_| SessionError::InvalidQuery)?;
    // Reviewed native archives use the exact compact writer representation.
    // This also rejects ambiguous duplicate keys in nested JSON Value payloads.
    if strict_native && encode_library(&library)? != archive.raw {
        return Err(SessionError::InvalidQuery);
    }
    Ok(library)
}

fn decode_archive(
    encoded: &str,
    storage: &str,
    kind: WorkbenchKind,
) -> Result<Library, SessionError> {
    let archive = parse_archive(encoded, kind)?;
    if archive.storage != storage {
        return Err(SessionError::InvalidQuery);
    }
    decode_archive_payload(&archive, false)
}

fn merge_records(
    library: &mut Library,
    incoming: impl IntoIterator<Item = Record>,
) -> Result<usize, SessionError> {
    let mut added = 0;
    for record in incoming {
        if let Some(existing) = library.records.iter().find(|old| old.id == record.id) {
            if existing != &record {
                return Err(SessionError::StorageConflict);
            }
        } else {
            if library.records.len() >= MAX_WORKBENCH_RECORDS {
                return Err(SessionError::StorageLimit);
            }
            library.records.push(record);
            added += 1;
        }
    }
    Ok(added)
}

fn snapshot(id: &str, binding: Binding, raw: Option<String>) -> WorkbenchSnapshot {
    let token = raw.as_ref().map(|s| digest(s.as_bytes()));
    WorkbenchSnapshot {
        id: id.to_owned(),
        scope: binding.scope,
        revision: binding.revision,
        starter_ids: binding.starters,
        lineup: binding.lineup,
        leader_ids: binding.leaders,
        raw,
        token,
    }
}
