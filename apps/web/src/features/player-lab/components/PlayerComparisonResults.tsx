import { useId, useMemo, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { ATTRIBUTE_LABELS, type AttributeKey, type PlayerExport, type ScoredRole } from '@managerhub/domain';
import { AttributeValue, getAttributeTier, SectionTabs } from '@managerhub/ui';
import { ReportPagination, reportPage } from '../../ReportPagination';

const SECTIONS = [{ id: 'attributes', label: 'Attributes' }, { id: 'roles', label: 'Role fit' }] as const;
export type CompareSection = typeof SECTIONS[number]['id'];
export type ComparisonPlayer = Pick<PlayerExport,'name'|'attributes'>;
type RoleComparison = { primary: readonly ScoredRole[]; other: readonly ScoredRole[] };

/** Shared presentation for the Browser and revision-bound native comparisons. */
export default function PlayerComparisonResults({primary,other,section,onSection,roles,roleStatus,missingAttributes}: {
  primary: ComparisonPlayer; other: ComparisonPlayer; section: CompareSection; onSection:(section:CompareSection)=>void;
  roles: RoleComparison|null; roleStatus?:ReactNode; missingAttributes: string;
}) {
  const {t} = useTranslation();
  const id = useId();
  const [page,setPage] = useState(0);
  const sorted = useMemo(() => (Object.keys(primary.attributes) as AttributeKey[]).filter(key =>
    getAttributeTier(primary.attributes[key]) !== undefined && getAttributeTier(other.attributes[key]) !== undefined
  ).sort((a,b)=>Math.abs(primary.attributes[b]! - other.attributes[b]!) -
    Math.abs(primary.attributes[a]! - other.attributes[a]!)),[primary.attributes,other.attributes]);
  const otherRoles = useMemo(() => new Map(roles?.other.map(role=>[role.id,role])),[roles?.other]);
  const range = reportPage(sorted.length,page,12);
  return <div className="compare-results">
    <SectionTabs<CompareSection> id={id} label={t('Comparison sections')}
      items={SECTIONS.map(item=>({...item,label:t(item.label)}))} active={section} onChange={onSection}/>
    <div role="tabpanel" id={id+'-panel'} aria-labelledby={id+'-tab-'+section}>
      {section==='attributes'?<>
        <h3>{t('Largest observed attribute differences')}</h3>
        {sorted.length?<>
          <table className="compare-table" aria-label={t('Observed player attribute comparisons')}>
            <thead><tr><th scope="col">{t('Attributes')}</th><th scope="col">{primary.name}</th><th scope="col">{other.name}</th></tr></thead>
            <tbody>{sorted.slice(range.start,range.end).map(key=><tr key={key}>
              <th scope="row">{t(ATTRIBUTE_LABELS[key])}</th>
              <td className={primary.attributes[key]!>other.attributes[key]!? 'compare-leading':''}><AttributeValue value={primary.attributes[key]}/></td>
              <td className={other.attributes[key]!>primary.attributes[key]!? 'compare-leading':''}><AttributeValue value={other.attributes[key]}/></td>
            </tr>)}</tbody>
          </table>
          <ReportPagination label={t('Attribute comparison page')} range={range} onChange={setPage}/>
        </>:<p className="module-disclaimer">{t(missingAttributes)}</p>}
      </>:<>
        <h3>{t('Role score comparison')}</h3>
        {roles?<table className="compare-table" aria-label={t('Role fit comparisons')}>
          <thead><tr><th scope="col">{t('Role fit')}</th><th scope="col">{primary.name}</th><th scope="col">{other.name}</th></tr></thead>
          <tbody>{roles.primary.map(role=>{
            const candidate=otherRoles.get(role.id);
            return <tr key={role.id}><th scope="row">{t(role.title)}</th>
              <td className={role.score!==null&&typeof candidate?.score==='number'&&role.score>candidate.score?'compare-leading':''}>{role.score??'—'}</td>
              <td className={role.score!==null&&typeof candidate?.score==='number'&&candidate.score>role.score?'compare-leading':''}>{candidate?.score??'—'}</td>
            </tr>;
          })}</tbody>
        </table>:roleStatus}
      </>}
    </div>
  </div>;
}
