import { lazy, Suspense, useEffect, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { formatCurrencyGbp } from '../format-save-values';
import NativePersonProfile from './NativePersonProfile';
import type { DecodedSaveMode } from '@managerhub/domain/fm2013-offline';
import type { NativeEntityKind, NativeSourceSelection } from './native-contract';
import type { NativeEntityDetail, NativeOrganizationDetail } from './native-entity-contract';
import { nativeSelection,nativeSelectionError,retryNativeRead } from './native-transport';

const RecruitmentPreviewPanel=lazy(()=>import('../player-lab/components/RecruitmentPreviewPanel'));
const NativeDevelopmentPanel = lazy(() => import('./NativeDevelopmentPanel'));
const NativeDraftEditor = lazy(() => import('./NativeDraftEditor'));
const NativeAttributeReport = lazy(() => import('./NativeAttributeReport'));
const NativePlayerCompare = lazy(() => import('./NativePlayerCompare'));

type Fact = readonly [label: string, value: ReactNode];

function organizationFacts(detail: NativeOrganizationDetail, t: (key: string) => string): readonly Fact[] {
  const provenance = (value: string) => t(value === 'decoded_save' ? 'Inline in save' : value === 'lang_db' ? 'Resolved via lang_db.dat' : 'Not stored in .fm save');
  switch (detail.kind) {
    case 'club': {
      const row = detail.record;
      return [
        ['Short name', row.shortName], ['Nickname', row.nickname || null],
        ['Nation', row.nationName ?? row.nationUid], ['City UID', row.cityUid], ['City name', row.cityName], ['Founded', row.yearFounded],
        ['Professional status', row.professionalStatus],
        ['Training facilities', row.trainingFacilities], ['Youth facilities', row.youthFacilities],
        ['Youth coaching', row.youthCoaching], ['Youth recruitment', row.youthRecruitment],
        ['Finance type', t({ basic: 'Basic', full: 'Full', none: 'None' }[row.financeType])],
        ['Cash balance', formatCurrencyGbp(row.balanceGbp)],
        ['Transfer budget', formatCurrencyGbp(row.transferBudgetGbp)],
        ['Season transfer budget (£)', formatCurrencyGbp(row.transferBudgetSeasonGbp)],
        ['Weekly wage bill', formatCurrencyGbp(row.weeklyWageBillGbp)],
        ['Wage budget', formatCurrencyGbp(row.weeklyWageBudgetGbp)],
        ['Reputation', row.firstTeamReputation], ['Stadium UID', row.primaryStadiumUid],
        ['Competition UID', row.primaryCompUid], ['Player count', row.playerCount], ['Staff count', row.staffCount]
      ];
    }
    case 'team': {
      const row = detail.record;
      return [
        ['Type', t(row.isNationalTeam ? 'National Team' : 'Club Team')], ['Club', row.identity.name],
        ['Team type', row.teamType], ['Reputation', row.reputation],
        ['Competition UID', row.compUid], ['Stadium UID', row.stadiumUid], ['Manager UID', row.managerPersonUid]
      ];
    }
    case 'stadium': {
      const row = detail.record;
      return [
        ['Name source', provenance(row.nameProvenance)], ['Capacity', row.capacity],
        ['Seating', row.seatingCapacity], ['Expansion', row.expansionCapacity],
        ['Owner', row.ownerClubName ?? row.ownerClubUid], ['City UID', row.cityUid], ['City name', row.cityName],
        ['Latitude', row.latitude], ['Longitude', row.longitude]
      ];
    }
    case 'nation': {
      const row = detail.record;
      return [['Short name', row.shortName], ['Club count', row.clubCount], ['Player count', row.playerCount], ['Staff count', row.staffCount]];
    }
    case 'competition': {
      const row = detail.record;
      return [['Name source', provenance(row.nameProvenance)], ['Short name', row.shortName], ['Teams count', row.teamCount], ['Sample clubs', row.sampleClubs.join(', ') || null]];
    }
  }
}

export default function NativeEntityProfile({ selection,onOpenSquad,id,kind,uid,mode,managedClubUid, onManageClub, onBrowseClub, onApplyDraft, onClose }: {
  readonly selection:NativeSourceSelection; readonly onOpenSquad:()=>void;
  readonly id: string; readonly kind: NativeEntityKind; readonly uid: number; readonly mode: DecodedSaveMode;
  readonly onApplyDraft: (token: string) => void;
  readonly managedClubUid: number | null; readonly onManageClub: (uid: number) => void; readonly onBrowseClub: (uid: number, kind: 'player' | 'staff' | 'team') => void; readonly onClose: () => void;
}) {
  const { t } = useTranslation();
  const [showDraft, setShowDraft] = useState(false);
  const [tab,setTab]=useState<'profile'|'attributes'|'development'|'recruitment'|'compare'>('profile');
  const [detail, setDetail] = useState<NativeEntityDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    void retryNativeRead(()=>nativeSelection.detail(id,kind,uid,mode),()=>current).then(result => {
      if (current) setDetail(result);
    }).catch(err => {
      if (current) setError(nativeSelectionError(err));
    });
    return () => { current = false; };
  }, [id, kind, uid, mode]);
  const active = detail?.id === id && detail.mode === mode && detail.kind === kind && detail.record.identity.uid === uid ? detail : null;
  return <section className="native-save-selection__profile" aria-label={t(mode === 'editor' ? 'Native Editor profile' : 'Native public profile')}>
    <div className="native-save-selection__head">
      <strong>{active?.record.identity.name ?? t(mode === 'editor' ? 'Native Editor profile' : 'Native public profile')} · {uid}</strong>
      {active?.kind === 'club' && active.record.playerCount > 0 &&
        <Button variant="quiet" disabled={uid === managedClubUid} onClick={() => onManageClub(uid)}>{t('Set native managed club')}</Button>}
      {active?.kind === 'club' && <>
        <Button variant="quiet" disabled={!active.record.playerCount} onClick={() => onBrowseClub(uid, 'player')}>{t('Browse club players')}</Button>
        <Button variant="quiet" disabled={!active.record.staffCount} onClick={() => onBrowseClub(uid, 'staff')}>{t('Browse club staff')}</Button>
        <Button variant="quiet" onClick={() => onBrowseClub(uid, 'team')}>{t('Browse club teams')}</Button>
      </>}
      <Button variant="quiet" onClick={onClose}>{t('Close native profile')}</Button>
    </div>
    {error && <p role="alert">{t(error)}</p>}
    {!error && !active && <p role="status">{t('Loading native profile…')}</p>}
    {active?.kind === 'player' && <nav className="native-person-tabs" aria-label={t('Player profile')}>
      <Button aria-pressed={tab==='profile'} variant={tab==='profile'?'primary':'quiet'} onClick={()=>setTab('profile')}>{t('Profile')}</Button>
      <Button aria-pressed={tab==='attributes'} variant={tab==='attributes'?'primary':'quiet'} onClick={()=>{setShowDraft(false);setTab('attributes');}}>{t('Attributes')}</Button>
      <Button aria-pressed={tab==='development'} variant={tab==='development'?'primary':'quiet'} onClick={()=>{setShowDraft(false);setTab('development');}}>{t('Development')}</Button>
      <Button aria-pressed={tab==='recruitment'} variant={tab==='recruitment'?'primary':'quiet'} onClick={()=>{setShowDraft(false);setTab('recruitment');}}>{t('Recruitment assessment')}</Button>
      <Button aria-pressed={tab==='compare'} variant={tab==='compare'?'primary':'quiet'} onClick={()=>{setShowDraft(false);setTab('compare');}}>{t('Compare')}</Button>
    </nav>}
    {active?.kind==='player'&&tab==='attributes'?<Suspense fallback={<p role="status">{t('Loading…')}</p>}>
      <NativeAttributeReport attributes={active.record.attributes} mode={active.mode}/>
    </Suspense>:active?.kind==='player'&&tab==='compare'?<Suspense fallback={<p role="status">{t('Loading…')}</p>}>
      <NativePlayerCompare key={active.id+':'+uid} selection={selection} primary={active.record}/>
    </Suspense>:active?.kind==='player'&&tab==='recruitment'?<Suspense fallback={<p role="status">{t('Calculating native scouting report…')}</p>}>
      <RecruitmentPreviewPanel native={selection} onOpenSquad={onOpenSquad} player={{
        id:selection.source.sha256.slice(0,12)+':'+uid,name:active.record.identity.name??active.record.fullName,
        clubUid:active.record.identity.clubUid,club:active.record.clubName,age:active.record.calendarAge,position:active.record.positionSummary
      }}/>
    </Suspense>:active?.kind==='player'&&tab==='development'? <Suspense fallback={<p role="status">{t('Calculating development scenario…')}</p>}>
      <NativeDevelopmentPanel id={active.id} mode={active.mode} player={active.record}/>
    </Suspense> : <>
    {active && mode === 'editor' && (active.kind === 'player' || active.kind === 'staff' || active.kind === 'club' || active.kind === 'stadium') && <details onToggle={event => setShowDraft(event.currentTarget.open)}>
      <summary>{t('Native draft editor')}</summary>
      {showDraft && <Suspense fallback={<p role="status">{t('Loading native draft fields…')}</p>}><NativeDraftEditor id={id} kind={active.kind} uid={uid} onApply={onApplyDraft}/></Suspense>}
    </details>}
    {active && (active.kind === 'player' || active.kind === 'staff' ? <NativePersonProfile detail={active}/> :
      <dl className="native-save-selection__facts">
        {organizationFacts(active, t).map(([label, value]) => <FactRow key={label} label={t(label)} value={value}/>)}
      </dl>)}
    </>}
  </section>;
}

function FactRow({ label, value }: { readonly label: string; readonly value: ReactNode }) {
  return <><dt>{label}</dt><dd>{value ?? '—'}</dd></>;
}
